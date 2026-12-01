// Blocs de commandes : chaque commande et sa sortie forment un bloc.
//
// Le shell intégré envoie OSC 133;D;<code> juste avant d'afficher son prompt :
// c'est à la fois la fin de la commande précédente et le début du bloc
// suivant. Le début de l'exécution est la touche Entrée tapée au prompt (cela
// marche avec tous les shells, PowerShell compris, sans autre séquence).
//
// Chaque bloc terminé reçoit une barre dans la marge (verte ou rouge), un
// repère dans la barre de défilement, et un menu au clic.

import type { IDecoration, IMarker, Terminal } from "@xterm/xterm";

export interface Block {
  prompt: IMarker;
  /** Ligne où Entrée a été tapée (null : pas encore exécutée). */
  start: IMarker | null;
  end: IMarker | null;
  code: number | null;
  command: string;
  startedAt: number;
  durationMs: number;
  deco: IDecoration | null;
}

export interface Finished {
  command: string;
  code: number | null;
  durationMs: number;
}

export interface BlockColors {
  ok: string;
  bad: string;
}

/** Commande tapée, sans le prompt qui la précède sur la ligne. */
export function stripPrompt(line: string): string {
  const t = line.replace(/\s+$/, "");
  const m = /[❯›➜λ$#>%»❱▶▸→](\s|$)/.exec(t);
  return (m ? t.slice(m.index + m[0].length) : t).trim();
}

const alive = (m: IMarker | null): m is IMarker => !!m && !m.isDisposed && m.line >= 0;

export class CommandBlocks {
  private list: Block[] = [];
  private current: Block | null = null;
  private nav: number | null = null;
  /** La commande en cours a été envoyée par Aether (texte exact connu). */
  private given = false;

  constructor(
    private term: Terminal,
    private colors: () => BlockColors,
    private onGutterClick: (b: Block, e: MouseEvent) => void,
  ) {}

  /** Bloc terminé le plus récent qui a une sortie. */
  get last(): Block | null {
    for (let i = this.list.length - 1; i >= 0; i--) if (this.list[i].end && alive(this.list[i].start)) return this.list[i];
    return null;
  }

  /** Dernière commande lancée (en cours ou terminée), pour enregistrer une disposition. */
  get lastCommand(): string | null {
    for (let i = this.list.length - 1; i >= 0; i--) if (this.list[i].start && this.list[i].command) return this.list[i].command;
    return null;
  }

  /** Commande en cours d'exécution (null : au prompt). */
  get runningCommand(): string | null {
    return this.current?.start ? this.current.command || null : null;
  }

  get running(): boolean {
    return !!this.current?.start;
  }

  private lineText(y: number): string {
    return this.term.buffer.active.getLine(y)?.translateToString(true) ?? "";
  }

  /** Entrée tapée au prompt : la commande démarre (`command` : déjà connue, envoyée par Aether). */
  onEnter(command?: string): void {
    const buf = this.term.buffer.active;
    if (buf.type !== "normal" || !this.current || this.current.start) return;
    const b = this.current;
    b.start = this.term.registerMarker(0);
    b.command = command?.trim() || stripPrompt(this.lineText(buf.baseY + buf.cursorY));
    this.given = !!command?.trim();
    b.startedAt = performance.now();
  }

  /**
   * Relit la commande en cours sur sa ligne : à l'appui sur Entrée, l'écho des
   * derniers caractères tapés (SSH, frappe rapide) n'est pas toujours arrivé.
   */
  refreshCommand(): void {
    const b = this.current;
    if (!b?.start || this.given || !alive(b.start)) return;
    const c = stripPrompt(this.lineText(b.start.line));
    if (c) b.command = c;
  }

  /** OSC 133;D : la commande en cours est finie, un nouveau prompt commence. */
  onPrompt(code: number | null): Finished | null {
    let done: Finished | null = null;
    const b = this.current;
    if (b?.start && alive(b.prompt)) {
      b.end = this.term.registerMarker(0);
      b.code = code;
      b.durationMs = performance.now() - b.startedAt;
      this.decorate(b);
      done = { command: b.command, code, durationMs: b.durationMs };
    }
    this.current = {
      prompt: this.term.registerMarker(0),
      start: null,
      end: null,
      code: null,
      command: "",
      startedAt: 0,
      durationMs: 0,
      deco: null,
    };
    this.list.push(this.current);
    this.prune();
    this.nav = null;
    return done;
  }

  private prune(): void {
    this.list = this.list.filter((b) => alive(b.prompt) || b === this.current);
    if (this.list.length > 2000) this.list.splice(0, this.list.length - 2000);
  }

  private decorate(b: Block): void {
    if (!b.end || !alive(b.end)) return;
    const height = Math.max(1, b.end.line - b.prompt.line);
    const c = this.colors();
    const color = b.code == null || b.code === 0 ? c.ok : c.bad;
    const deco = this.term.registerDecoration({
      marker: b.prompt,
      x: 0,
      width: 1,
      height,
      layer: "top",
      overviewRulerOptions: { color, position: "left" },
    });
    if (!deco) return;
    b.deco = deco;
    deco.onRender((el) => {
      el.classList.add("block-gutter");
      el.classList.toggle("bad", color === c.bad);
      el.style.setProperty("--block-color", color);
      el.title = `${b.command || "commande"} — ${b.code == null ? "terminée" : b.code === 0 ? "réussie" : `code ${b.code}`}${b.durationMs >= 1000 ? `, ${formatDuration(b.durationMs)}` : ""} · clic : menu`;
      if (!el.dataset.wired) {
        el.dataset.wired = "1";
        el.addEventListener("mousedown", (e) => {
          e.preventDefault();
          e.stopPropagation();
        });
        el.addEventListener("click", (e) => this.onGutterClick(b, e));
      }
    });
  }

  /** Lignes de la sortie d'un bloc, lignes repliées recollées. */
  output(b: Block): string {
    if (!alive(b.start) || !alive(b.end)) return "";
    const buf = this.term.buffer.active;
    const lines: string[] = [];
    for (let y = b.start.line + 1; y < b.end.line; y++) {
      const l = buf.getLine(y);
      if (!l) continue;
      const text = l.translateToString(true);
      if (l.isWrapped && lines.length) lines[lines.length - 1] += text;
      else lines.push(text);
    }
    while (lines.length && !lines[lines.length - 1].trim()) lines.pop();
    return lines.join("\n");
  }

  selectOutput(b: Block): void {
    if (!alive(b.start) || !alive(b.end) || b.end.line - b.start.line < 2) return;
    this.term.selectLines(b.start.line + 1, b.end.line - 1);
  }

  /** Va au prompt précédent (-1) ou suivant (1), depuis le haut de l'écran. */
  jump(step: 1 | -1): boolean {
    const prompts = this.list.filter((b) => alive(b.prompt)).map((b) => b.prompt.line);
    if (!prompts.length) return false;
    const buf = this.term.buffer.active;
    const from = this.nav ?? buf.viewportY;
    let target: number | undefined;
    if (step < 0) target = [...prompts].reverse().find((l) => l < from);
    else target = prompts.find((l) => l > from);
    if (target == null) {
      if (step > 0) this.term.scrollToBottom();
      this.nav = null;
      return step > 0;
    }
    this.nav = target;
    this.term.scrollToLine(target);
    this.flash(target);
    return true;
  }

  private flash(line: number): void {
    const marker = this.term.registerMarker(line - (this.term.buffer.active.baseY + this.term.buffer.active.cursorY));
    const d = this.term.registerDecoration({ marker, x: 0, width: this.term.cols, layer: "bottom" });
    d?.onRender((el) => el.classList.add("block-flash"));
    window.setTimeout(() => {
      d?.dispose();
      marker.dispose();
    }, 700);
  }

  /** Couleurs changées (thème) : les barres existantes se redessinent. */
  recolor(): void {
    for (const b of this.list) {
      if (!b.deco) continue;
      b.deco.dispose();
      b.deco = null;
      this.decorate(b);
    }
  }

  dispose(): void {
    for (const b of this.list) {
      b.deco?.dispose();
      for (const m of [b.prompt, b.start, b.end]) m?.dispose();
    }
    this.list = [];
    this.current = null;
  }
}

export function formatDuration(ms: number): string {
  const s = Math.round(ms / 1000);
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m} min ${String(s % 60).padStart(2, "0")} s`;
  return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")}`;
}
