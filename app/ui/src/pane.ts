// Un panneau = un terminal xterm.js relié à une session PTY du backend.

import { Terminal, type IDisposable } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebglAddon } from "@xterm/addon-webgl";
import * as ipc from "./ipc";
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
    this.el = h("div", { class: "pane", "data-pane": String(this.id) }, this.head, termHost, this.badge, resize);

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
      windowsPty: host.platform() === "windows" ? { backend: "conpty", buildNumber: host.windowsBuild() ?? undefined } : undefined,
    });
    this.term.loadAddon(this.fit);
    this.term.loadAddon(this.search);
    this.term.loadAddon(new Unicode11Addon());
    this.term.unicode.activeVersion = "11";
    this.term.open(termHost);
    this.enableWebgl();
    this.applyConfig(cfg);

    // Les raccourcis d'Aether passent avant le shell.
    this.term.attachCustomKeyEventHandler((e) => {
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
        if (!this.host.config().main.general.copy_on_select) return;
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
          this.host.onPaneChanged(this);
        }
        return true;
      }),
    );

    this.el.addEventListener("mousedown", () => this.host.onPaneFocus(this));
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

  private onInput(d: string): void {
    if (this.exited) {
      if (d === "\r") this.host.onPaneCloseRequest(this);
      else if (d === "r" || d === "R") {
        this.term.reset();
        void this.start();
      }
      return;
    }
    if (this.sessionId != null) void ipc.writeSession(this.sessionId, d);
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
    this.headPips.replaceChildren(
      ...(st.group && st.group[1] > 1 ? Array.from({ length: st.group[1] }, (_, i) => h("span", { class: i === st.group![0] ? "pip on" : "pip" })) : []),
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

  dispose(): void {
    this.resizeObserver.disconnect();
    clearTimeout(this.resizeTimer);
    clearTimeout(this.copyTimer);
    if (this.sessionId != null) void ipc.killSession(this.sessionId);
    this.sessionId = null;
    for (const d of this.disposables) d.dispose();
    this.term.dispose();
    this.el.remove();
  }
}
