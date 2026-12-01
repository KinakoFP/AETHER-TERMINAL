// Un panneau = un terminal xterm.js relié à une session PTY du backend.

import { Terminal, type IDisposable } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebglAddon } from "@xterm/addon-webgl";
import { ImageAddon } from "@xterm/addon-image";
import { CommandBlocks, type Block, type Finished } from "./blocks";
import { move, span, type BufferView, type Pos } from "./copymode";
import * as ipc from "./ipc";
import { findLinks, type Found } from "./links";
import { parseOsc133, parseOsc7, parseOsc9 } from "./osc";
import { effectiveOpacity, xtermTheme } from "./theme";
import type { Config, Profile, Theme } from "./types";
import { h } from "./ui";

export interface PaneHost {
  config(): Config;
  windowsBuild(): number | null;
  platform(): string;
  onPaneFocus(pane: TerminalPane): void;
  onPaneChanged(pane: TerminalPane): void;
  onPaneCloseRequest(pane: TerminalPane): void;
  copy(text: string): void;
  paste(pane: TerminalPane): void;
  handleKey(e: KeyboardEvent): boolean;
  /** Bureau en tuiles : on saisit l'en-tête (zone vide) pour déplacer la fenêtre. */
  onHeaderGrab(pane: TerminalPane, e: MouseEvent): void;
  /** Coin bas-droit d'une fenêtre indépendante : redimensionner. */
  onResizeGrab(pane: TerminalPane, e: MouseEvent): void;
  onHeaderClose(pane: TerminalPane): void;
  onHeaderZoom(pane: TerminalPane): void;
  onHeaderMenu(pane: TerminalPane, e: MouseEvent): void;
  /** Texte tapé (ou collé) dans une fenêtre : diffusé si l'envoi à toutes est actif. */
  onTyped(pane: TerminalPane, data: string): void;
  /** Une commande vient de se terminer (blocs de commandes). */
  onCommandDone(pane: TerminalPane, done: Finished): void;
  /** Clic sur la barre d'un bloc de commande. */
  onBlockMenu(pane: TerminalPane, block: Block, e: MouseEvent): void;
  /** Mode copie : « / » ouvre la recherche. */
  openSearch(pane: TerminalPane): void;
  notice(text: string, kind?: "info" | "error"): void;
}

/** Racine de la distribution d'un profil WSL, vue de Windows. */
function wslRoot(p: Profile | null): string | null {
  if (!p || p.kind !== "wsl") return null;
  const i = p.args.indexOf("-d");
  return i >= 0 && p.args[i + 1] ? `\\\\wsl.localhost\\${p.args[i + 1]}` : null;
}

const SVG_NS = "http://www.w3.org/2000/svg";

/** Petite icône à traits (logo, maison, croix) pour l'en-tête. */
function icon(paths: string[], size = 13, width = 2.3): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", String(width));
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  for (const d of paths) {
    const p = document.createElementNS(SVG_NS, "path");
    p.setAttribute("d", d);
    svg.append(p);
  }
  return svg;
}

export interface HeaderState {
  title: string;
  /** Place dans le groupe : [index, taille], ou null pour une fenêtre indépendante. */
  group: [number, number] | null;
  /** Code de sortie de la dernière commande (null : inconnu). */
  status: number | null;
}

let nextPaneId = 1;

export class TerminalPane {
  readonly id = nextPaneId++;
  readonly el: HTMLDivElement;
  /** Numéro du panneau dans l'onglet (Alt+1…9). */
  readonly badge: HTMLSpanElement;
  /** En-tête façon Arch (bureau en tuiles) : titre, groupe, zone de prise, statut, fermer. */
  readonly head: HTMLDivElement;
  private headTitle: HTMLSpanElement;
  private headPips: HTMLSpanElement;
  private headStatus: HTMLSpanElement;
  readonly term: Terminal;
  readonly search = new SearchAddon();
  private fit = new FitAddon();
  private webgl: WebglAddon | null = null;
  private disposables: IDisposable[] = [];
  private resizeObserver: ResizeObserver;
  private fitQueued = false;
  private resizeTimer: number | undefined;
  private copyTimer: number | undefined;
  readonly blocks: CommandBlocks;
  /** Mode copie au clavier : curseur, début de sélection, sélection par lignes. */
  private copy: { cur: Pos; anchor: Pos | null; lines: boolean } | null = null;
  private copyHint: HTMLDivElement;
  private reconnectTimer: number | undefined;
  private reconnectTries = 0;
  private startedAt = 0;
  /** Résolu au premier prompt du shell (ou après 4 s sans intégration). */
  private ready: Promise<void>;
  private markReady!: () => void;

  sessionId: number | null = null;
  pid: number | null = null;
  profile: Profile | null = null;
  title = "";
  cwd: string | null = null;
  lastExit: number | null = null;
  exited = false;
  exitCode: number | null = null;
  fontDelta = 0;

  constructor(
    private host: PaneHost,
    private requestedProfile: string | null,
    private startCwd: string | null,
  ) {
    const termHost = h("div", { class: "term-host" });
    this.badge = h("span", { class: "pane-badge", "aria-hidden": "true" });
    this.headTitle = h("span", { class: "ph-title" });
    this.headPips = h("span", { class: "ph-pips", "aria-hidden": "true" });
    this.headStatus = h("span", { class: "ph-status" });
    const caps = h("span", { class: "ph-caps" });
    caps.append(icon(["M4 20 12 4l8 16", "M8.5 14h7"]), icon(["M3 11 12 4l9 7", "M5.5 9.5V20h13V9.5"], 13, 2.1), this.headTitle, this.headPips);
    const grab = h("span", { class: "ph-grab", title: "Tenir ici pour déplacer la fenêtre (double-clic : zoom)" });
    grab.append(h("span", { class: "ph-grip", "aria-hidden": "true" }));
    const close = h("button", { class: "ph-close", type: "button", title: "Fermer (Ctrl+Q)", "aria-label": "Fermer la fenêtre" });
    close.append(icon(["M6 6l12 12", "M18 6 6 18"], 11, 2));
    this.head = h(
      "div",
      { class: "pane-head" },
      h("span", { class: "ph-bracket l" }),
      h("span", { class: "ph-dith" }),
      caps,
      h("span", { class: "ph-dith" }),
      grab,
      h("span", { class: "ph-dith soft" }),
      this.headStatus,
      h("span", { class: "ph-dith soft" }),
      close,
      h("span", { class: "ph-bracket r" }),
    );
    grab.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      this.host.onPaneFocus(this);
      this.host.onHeaderGrab(this, e);
    });
    grab.addEventListener("dblclick", () => this.host.onHeaderZoom(this));
    this.head.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      e.stopPropagation();
      this.host.onHeaderMenu(this, e);
    });
    close.addEventListener("mousedown", (e) => e.preventDefault());
    close.addEventListener("click", () => this.host.onHeaderClose(this));
    const resize = h("span", { class: "pane-resize", title: "Redimensionner" });
    resize.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();
      this.host.onResizeGrab(this, e);
    });
    this.copyHint = h(
      "div",
      { class: "copy-hint" },
      h("b", {}, "MODE COPIE"),
      " ←↓↑→ hjkl · w b · 0 $ · g G · v sélection · V lignes · y copier · / chercher · Échap",
    );
    this.copyHint.hidden = true;
    this.ready = new Promise((r) => (this.markReady = r));
    this.el = h("div", { class: "pane", "data-pane": String(this.id) }, this.head, termHost, this.badge, resize, this.copyHint);
    // Apparition façon Hyprland (la classe est retirée à la fin de l'animation).
    this.el.classList.add("anim-in");
    this.el.addEventListener("animationend", (e) => {
      if (e.target === this.el) this.el.classList.remove("anim-in");
    });

    const cfg = host.config();
    this.term = new Terminal({
      allowProposedApi: true,
      allowTransparency: true,
      scrollback: cfg.main.general.scrollback,
      fontFamily: cfg.appearance.font.family,
      fontSize: cfg.appearance.font.size,
      lineHeight: cfg.appearance.font.line_height,
      cursorStyle: cfg.appearance.cursor.style,
      cursorBlink: cfg.appearance.cursor.blink,
      macOptionIsMeta: true,
      rightClickSelectsWord: false,
      overviewRuler: { width: 8 },
      // Liens OSC 8 (ls --hyperlink, gcc…) : Ctrl+clic, comme les autres liens.
      linkHandler: {
        activate: (e, uri) => this.openUri(e, uri),
        allowNonHttpProtocols: true,
      },
      windowsPty: host.platform() === "windows" ? { backend: "conpty", buildNumber: host.windowsBuild() ?? undefined } : undefined,
    });
    this.term.loadAddon(this.fit);
    this.term.loadAddon(this.search);
    this.term.loadAddon(new Unicode11Addon());
    this.term.unicode.activeVersion = "11";
    this.term.open(termHost);
    this.enableWebgl();
    if (cfg.main.general.images) {
      try {
        this.term.loadAddon(new ImageAddon({ sixelSupport: true, iipSupport: true, storageLimit: 64, showPlaceholder: true }));
      } catch (e) {
        console.warn("images indisponibles", e);
      }
    }
    this.blocks = new CommandBlocks(
      this.term,
      () => {
        const t = this.theme(this.host.config());
        return { ok: t.ui.success, bad: t.ui.danger };
      },
      (b, e) => this.host.onBlockMenu(this, b, e),
    );
    this.registerLinks();
    this.applyConfig(cfg);

    // Les raccourcis d'Aether passent avant le shell ; le mode copie avant tout.
    this.term.attachCustomKeyEventHandler((e) => {
      if (this.copy) {
        if (e.type === "keydown") this.copyKey(e);
        e.preventDefault();
        return false;
      }
      if (e.type !== "keydown") return true;
      return !this.host.handleKey(e);
    });

    this.disposables.push(
      this.term.onData((d) => this.onInput(d)),
      this.term.onBinary((d) => {
        if (this.sessionId != null && !this.exited) {
          void ipc.writeSessionBinary(this.sessionId, Array.from(d, (c) => c.charCodeAt(0) & 0xff));
        }
      }),
      this.term.onTitleChange((t) => {
        this.title = t;
        this.host.onPaneChanged(this);
      }),
      // Copie à la sélection : on attend que la souris s'arrête, sinon chaque
      // pixel de glissement réécrirait le presse-papiers.
      this.term.onSelectionChange(() => {
        clearTimeout(this.copyTimer);
        if (this.copy || !this.host.config().main.general.copy_on_select) return;
        this.copyTimer = window.setTimeout(() => {
          if (this.term.hasSelection()) this.host.copy(this.term.getSelection());
        }, 120);
      }),
      this.term.parser.registerOscHandler(7, (data) => {
        const p = parseOsc7(data);
        if (p) this.setCwd(p);
        return true;
      }),
      this.term.parser.registerOscHandler(9, (data) => {
        const p = parseOsc9(data);
        if (p) this.setCwd(p);
        return p != null;
      }),
      this.term.parser.registerOscHandler(133, (data) => {
        const r = parseOsc133(data);
        if (r) {
          this.lastExit = r.code;
          this.markReady();
          const done = this.blocks.onPrompt(r.code);
          if (done) this.host.onCommandDone(this, done);
          this.host.onPaneChanged(this);
        }
        return true;
      }),
    );

    this.el.addEventListener("mousedown", () => {
      if (this.copy) this.exitCopyMode();
      this.host.onPaneFocus(this);
    });
    this.term.textarea?.addEventListener("focus", () => this.host.onPaneFocus(this));
    // Clic droit : copie s'il y a une sélection, colle sinon (comme Windows Terminal).
    this.el.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      if (this.term.hasSelection()) {
        this.host.copy(this.term.getSelection());
        this.term.clearSelection();
      } else {
        this.host.paste(this);
      }
    });

    this.resizeObserver = new ResizeObserver(() => this.queueFit());
    this.resizeObserver.observe(termHost);
  }

  private enableWebgl(): void {
    try {
      const addon = new WebglAddon();
      addon.onContextLoss(() => {
        // Le GPU a perdu le contexte : on revient au rendu DOM, sans planter.
        addon.dispose();
        this.webgl = null;
      });
      this.term.loadAddon(addon);
      this.webgl = addon;
    } catch (e) {
      console.warn("WebGL indisponible, rendu DOM utilisé", e);
      this.webgl = null;
    }
  }

  get renderer(): "webgl" | "dom" {
    return this.webgl ? "webgl" : "dom";
  }

  async start(): Promise<void> {
    this.fitNow();
    this.exited = false;
    this.exitCode = null;
    this.startedAt = Date.now();
    try {
      const r = await ipc.spawnSession(this.requestedProfile, this.term.cols, this.term.rows, this.startCwd, (data) => this.term.write(data));
      this.sessionId = r.id;
      this.pid = r.pid;
      this.profile = r.profile;
      this.requestedProfile = r.profile.id;
      this.applyConfig(this.host.config());
      this.host.onPaneChanged(this);
    } catch (e) {
      this.exited = true;
      this.term.write(`\x1b[31mImpossible de démarrer le shell :\x1b[0m ${String(e)}\r\n`);
      this.term.write("\x1b[2mVérifiez profiles.toml (Ctrl+, ouvre le dossier de configuration).\x1b[0m\r\n");
      this.host.onPaneChanged(this);
    }
  }

  /** Appelé quand le processus de la session se termine. */
  markExited(code: number | null): void {
    this.exited = true;
    this.exitCode = code;
    this.sessionId = null;
    // Connexion perdue (SSH…) : on relance tout seul, de plus en plus lentement.
    if (code !== 0 && this.profile?.reconnect) {
      if (Date.now() - this.startedAt > 15_000) this.reconnectTries = 0;
      this.reconnectTries++;
      const delay = Math.min(30, 2 ** Math.min(this.reconnectTries, 5));
      this.term.write(
        `\r\n\x1b[33m● Connexion perdue (code ${code ?? "inconnu"}) — reconnexion dans ${delay} s\x1b[0m  ` +
          "\x1b[2mÉchap : annuler · Entrée : maintenant\x1b[0m\r\n",
      );
      this.reconnectTimer = window.setTimeout(() => this.reconnectNow(), delay * 1000);
      this.host.onPaneChanged(this);
      return;
    }
    // « exit » (code 0) : la fenêtre se ferme, comme un terminal sous Arch.
    // En cas d'erreur, on laisse le message pour pouvoir le lire.
    if (code === 0) {
      this.host.onPaneChanged(this);
      window.setTimeout(() => this.host.onPaneCloseRequest(this), 120);
      return;
    }
    const color = code === 0 ? "32" : "31";
    this.term.write(
      `\r\n\x1b[${color}m● Processus terminé (code ${code ?? "inconnu"})\x1b[0m  ` +
        "\x1b[2mEntrée : fermer · R : relancer\x1b[0m\r\n",
    );
    this.host.onPaneChanged(this);
  }

  private reconnectNow(): void {
    clearTimeout(this.reconnectTimer);
    this.reconnectTimer = undefined;
    this.term.write("\x1b[2m── reconnexion ──\x1b[0m\r\n");
    void this.start();
  }

  private onInput(d: string): void {
    if (this.exited && this.reconnectTimer !== undefined) {
      if (d === "\r") this.reconnectNow();
      else if (d === "\x1b") {
        clearTimeout(this.reconnectTimer);
        this.reconnectTimer = undefined;
        this.term.write("\x1b[2mReconnexion annulée. Entrée : fermer · R : relancer\x1b[0m\r\n");
      }
      return;
    }
    if (this.exited) {
      if (d === "\r") this.host.onPaneCloseRequest(this);
      else if (d === "r" || d === "R") {
        this.term.reset();
        void this.start();
      }
      return;
    }
    if (d === "\r") this.blocks.onEnter();
    if (this.sessionId != null) void ipc.writeSession(this.sessionId, d);
    this.host.onTyped(this, d);
  }

  /** Attend que le shell soit prêt à recevoir une commande. */
  whenReady(): Promise<void> {
    return Promise.race([this.ready, new Promise<void>((r) => window.setTimeout(r, 4000))]);
  }

  /** Envoie du texte brut au shell (diffusion depuis une autre fenêtre, disposition nommée). */
  send(data: string): void {
    if (this.sessionId != null && !this.exited) {
      if (data.endsWith("\r")) this.blocks.onEnter(data.length > 1 ? data.slice(0, -1) : undefined);
      void ipc.writeSession(this.sessionId, data);
    }
  }

  // --------------------------------------------------------------- liens

  /** Chemins vus dans un shell WSL : traduits en chemins Windows (\\wsl.localhost\…). */
  private hostPath(p: string): string {
    const root = wslRoot(this.profile);
    if (!root) return p;
    if (p.startsWith("/")) return root + p.replace(/\//g, "\\");
    if (p.startsWith("~")) return p; // dossier personnel Windows : rien de mieux à faire
    if (this.cwd?.startsWith("/")) return `${root}${this.cwd.replace(/\//g, "\\")}\\${p.replace(/^\.\//, "").replace(/\//g, "\\")}`;
    return p;
  }

  private registerLinks(): void {
    let hint: HTMLDivElement | null = null;
    const showHint = (e: MouseEvent, text: string) => {
      hint?.remove();
      hint = h("div", { class: "link-hint" }, text);
      hint.style.left = `${e.clientX + 12}px`;
      hint.style.top = `${e.clientY + 14}px`;
      document.body.append(hint);
    };
    const hideHint = () => {
      hint?.remove();
      hint = null;
    };
    this.disposables.push(
      this.term.registerLinkProvider({
        provideLinks: (y, callback) => {
          const line = this.term.buffer.active.getLine(y - 1);
          if (!line) return callback(undefined);
          // Texte et colonne de chaque caractère (les caractères larges prennent 2 cases).
          let text = "";
          const cols: number[] = [];
          for (let x = 0; x < line.length; x++) {
            const cell = line.getCell(x);
            if (!cell) break;
            if (cell.getWidth() === 0) continue;
            const ch = cell.getChars() || " ";
            for (let i = 0; i < ch.length; i++) {
              text += ch[i];
              cols.push(x);
            }
          }
          const found = findLinks(text);
          if (!found.length) return callback(undefined);
          const make = (f: Found, target: string) => ({
            range: { start: { x: cols[f.start] + 1, y }, end: { x: cols[f.end - 1] + 1, y } },
            text: text.slice(f.start, f.end),
            decorations: { pointerCursor: true, underline: true },
            activate: (e: MouseEvent) => this.activateLink(e, f, target),
            hover: (e: MouseEvent) => showHint(e, f.kind === "url" ? "Ctrl+clic : ouvrir le lien" : `Ctrl+clic : ouvrir${f.line ? ` à la ligne ${f.line}` : ""}`),
            leave: hideHint,
          });
          const urls = found.filter((f) => f.kind === "url").map((f) => make(f, f.target));
          const paths = found.filter((f) => f.kind === "path");
          if (!paths.length) return callback(urls);
          const wsl = !!wslRoot(this.profile);
          ipc
            .resolvePaths(wsl ? null : this.cwd, paths.map((p) => this.hostPath(p.target)))
            .then((res) => {
              const ok = paths.flatMap((p, i) => (res[i] ? [make(p, res[i]!)] : []));
              callback([...urls, ...ok].sort((a, b) => a.range.start.x - b.range.start.x));
            })
            .catch(() => callback(urls));
        },
      }),
    );
  }

  private activateLink(e: MouseEvent, f: Found, target: string): void {
    if (!(e.ctrlKey || e.metaKey)) return;
    const done = f.kind === "url" ? ipc.openUrl(target) : ipc.openPath(target, f.line, f.col);
    done.catch((err) => this.host.notice(String(err), "error"));
  }

  private openUri(e: MouseEvent, uri: string): void {
    if (!(e.ctrlKey || e.metaKey)) {
      this.host.notice("Ctrl+clic pour ouvrir le lien");
      return;
    }
    if (uri.startsWith("file://")) {
      let p = decodeURIComponent(uri.replace(/^file:\/\/[^/]*/, ""));
      if (/^\/[A-Za-z]:/.test(p)) p = p.slice(1);
      ipc.openPath(this.hostPath(p), null, null).catch((err) => this.host.notice(String(err), "error"));
    } else ipc.openUrl(uri).catch((err) => this.host.notice(String(err), "error"));
  }

  // ----------------------------------------------------------- mode copie

  get copying(): boolean {
    return this.copy != null;
  }

  enterCopyMode(): void {
    if (this.copy) return this.exitCopyMode();
    const b = this.term.buffer.active;
    this.copy = { cur: { x: b.cursorX, y: b.baseY + b.cursorY }, anchor: null, lines: false };
    this.el.classList.add("copy-mode");
    this.copyHint.hidden = false;
    this.renderCopy();
  }

  exitCopyMode(): void {
    if (!this.copy) return;
    this.copy = null;
    this.term.clearSelection();
    this.el.classList.remove("copy-mode");
    this.copyHint.hidden = true;
    this.ready = new Promise((r) => (this.markReady = r));
    this.term.scrollToBottom();
  }

  private view(): BufferView {
    const b = this.term.buffer.active;
    return {
      length: b.length,
      cols: this.term.cols,
      rows: this.term.rows,
      viewportY: b.viewportY,
      line: (y) => b.getLine(y)?.translateToString(false) ?? "",
    };
  }

  private copyKey(e: KeyboardEvent): void {
    const c = this.copy!;
    const k = e.key;
    if (["Shift", "Control", "Alt", "Meta"].includes(k)) return;
    if (k === "Escape" || k === "q") {
      if (c.anchor) {
        c.anchor = null;
        c.lines = false;
      } else return this.exitCopyMode();
    } else if (k === "v" && !e.ctrlKey) {
      c.anchor = c.anchor && !c.lines ? null : { ...c.cur };
      c.lines = false;
    } else if (k === "V") {
      c.anchor = c.anchor && c.lines ? null : { ...c.cur };
      c.lines = true;
    } else if (k === "y" || k === "Enter") {
      // Sans sélection : la ligne du curseur (comme « yy »).
      const text = c.anchor ? this.term.getSelection() : this.view().line(c.cur.y).replace(/\s+$/, "");
      if (text) this.host.copy(text);
      this.host.notice(text ? `Copié (${text.length} caractère${text.length > 1 ? "s" : ""})` : "Rien à copier");
      return this.exitCopyMode();
    } else if (k === "/") {
      this.exitCopyMode();
      this.host.openSearch(this);
      return;
    } else {
      const n = move(c.cur, k, this.view(), e.ctrlKey);
      if (!n) return;
      c.cur = n;
    }
    this.renderCopy();
  }

  private renderCopy(): void {
    const c = this.copy;
    if (!c) return;
    const b = this.term.buffer.active;
    if (c.cur.y < b.viewportY) this.term.scrollToLine(c.cur.y);
    else if (c.cur.y >= b.viewportY + this.term.rows) this.term.scrollToLine(c.cur.y - this.term.rows + 1);
    if (c.anchor && c.lines) this.term.selectLines(Math.min(c.anchor.y, c.cur.y), Math.max(c.anchor.y, c.cur.y));
    else if (c.anchor) {
      const s = span(c.anchor, c.cur, this.term.cols);
      this.term.select(s.x, s.y, s.length);
    } else this.term.select(c.cur.x, c.cur.y, 1);
  }

  write(text: string): void {
    if (this.sessionId != null && !this.exited) {
      // Le collage passe par xterm pour respecter le mode « bracketed paste ».
      this.term.paste(text);
    }
  }

  private setCwd(p: string): void {
    this.cwd = p;
    this.host.onPaneChanged(this);
  }

  private theme(cfg: Config): Theme {
    const id = this.profile?.theme ?? cfg.appearance.theme;
    return cfg.themes[id] ?? cfg.themes[cfg.appearance.theme];
  }

  applyConfig(cfg: Config): void {
    const t = this.theme(cfg);
    const base = this.profile?.font_size ?? cfg.appearance.font.size;
    const o = this.term.options;
    o.theme = xtermTheme(t);
    o.fontFamily = cfg.appearance.font.family;
    o.fontSize = Math.max(6, Math.min(72, base + this.fontDelta));
    o.lineHeight = cfg.appearance.font.line_height;
    o.fontWeight = cfg.appearance.font.weight as never;
    o.fontWeightBold = cfg.appearance.font.weight_bold as never;
    o.cursorStyle = cfg.appearance.cursor.style;
    o.cursorBlink = cfg.appearance.cursor.blink;
    o.scrollback = cfg.main.general.scrollback;
    o.theme = { ...xtermTheme(t), overviewRulerBorder: "transparent" };
    // Thème propre au profil : le fond du panneau suit ce thème.
    if (this.profile?.theme && cfg.themes[this.profile.theme]) {
      const bg = t.terminal.background;
      const a = effectiveOpacity(cfg, t);
      const n = Number.parseInt(bg.slice(1, 7), 16);
      this.el.style.setProperty("--pane-bg", `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${a})`);
    } else {
      this.el.style.removeProperty("--pane-bg");
    }
    this.queueFit();
  }

  zoom(delta: number | "reset"): void {
    this.fontDelta = delta === "reset" ? 0 : this.fontDelta + delta;
    this.applyConfig(this.host.config());
  }

  queueFit(): void {
    if (this.fitQueued) return;
    this.fitQueued = true;
    requestAnimationFrame(() => {
      this.fitQueued = false;
      this.fitNow();
    });
  }

  private fitNow(): void {
    if (!this.el.isConnected || this.el.clientWidth === 0) return;
    const before = `${this.term.cols}x${this.term.rows}`;
    try {
      this.fit.fit();
    } catch {
      return;
    }
    if (`${this.term.cols}x${this.term.rows}` !== before) {
      this.host.onPaneChanged(this);
      clearTimeout(this.resizeTimer);
      this.resizeTimer = window.setTimeout(() => {
        if (this.sessionId != null) void ipc.resizeSession(this.sessionId, this.term.cols, this.term.rows);
      }, 30);
    }
  }

  focus(): void {
    this.term.focus();
  }

  setHeader(st: HeaderState): void {
    if (this.headTitle.textContent !== st.title) this.headTitle.textContent = st.title;
    // Au-delà de 5 fenêtres, des points prendraient trop de place : « 3/7 ».
    const g = st.group;
    this.headPips.replaceChildren(
      ...(g && g[1] > 5
        ? [h("span", { class: "pip-text" }, `${g[0] + 1}/${g[1]}`)]
        : g && g[1] > 1
          ? Array.from({ length: g[1] }, (_, i) => h("span", { class: i === g[0] ? "pip on" : "pip" }))
          : []),
    );
    const ok = st.status == null || st.status === 0;
    this.headStatus.textContent = ok ? "✓" : `✗ ${st.status}`;
    this.headStatus.classList.toggle("bad", !ok);
  }

  get alive(): boolean {
    return this.sessionId != null && !this.exited;
  }

  get displayTitle(): string {
    return this.title || this.profile?.name || "Terminal";
  }

  /** Couleurs du thème changées : les barres des blocs suivent. */
  recolorBlocks(): void {
    this.blocks.recolor();
  }

  dispose(): void {
    this.resizeObserver.disconnect();
    clearTimeout(this.resizeTimer);
    clearTimeout(this.copyTimer);
    clearTimeout(this.reconnectTimer);
    this.blocks.dispose();
    if (this.sessionId != null) void ipc.killSession(this.sessionId);
    this.sessionId = null;
    for (const d of this.disposables) d.dispose();
    this.term.dispose();
    this.el.remove();
  }
}
