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
import { ACTION_LABEL, HINT_ACTIONS, canOpen, findHints, labels, type HintAction, type HintMatch } from "./hints";
import { findLinks, type Found } from "./links";
import { parseOsc133, parseOsc52, parseOsc6973, parseOsc7, parseOsc9 } from "./osc";
import { convexHull, corners, isJump, trailProgress, type Pt } from "./trail";
import { firstWord, sharedHistory, suggestFor } from "./suggest";
import { NO_EFFECTS, ruleEffects, sshHostOf, sshHostOfCommand, type PaneFacts, type RuleEffects } from "./rules";
import { effectiveOpacity, rgba, solidHex, xtermTheme } from "./theme";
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
  /** Un programme demande une fenêtre avec un profil existant (OSC 6973, aessh). */
  openProfile(pane: TerminalPane, profileId: string): void;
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

/**
 * Panneaux rendus en WebGL. Les terminaux de même police et même thème
 * partagent un atlas de glyphes : quand il grossit, fusionne ses pages ou est
 * vidé, seul le panneau qui dessine à ce moment-là se met à jour ; les autres
 * gardent des positions de glyphes périmées et affichent des blocs illisibles
 * jusqu'à leur prochain changement. On redessine donc tous les panneaux.
 */
const glPanes = new Set<TerminalPane>();
let atlasFrame = 0;
let atlasClear = false;
let atlasWatch = false;

function queueAtlasRepair(clear: boolean): void {
  atlasClear ||= clear;
  if (atlasFrame) return;
  atlasFrame = requestAnimationFrame(() => {
    atlasFrame = 0;
    const c = atlasClear;
    atlasClear = false;
    for (const p of glPanes) p.repaint(c);
  });
}

/** Retour de veille, fenêtre réaffichée, police chargée : le GPU a pu perdre les textures sans le dire. */
function watchAtlas(): void {
  if (atlasWatch) return;
  atlasWatch = true;
  window.addEventListener("focus", () => queueAtlasRepair(true));
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") queueAtlasRepair(true);
  });
  document.fonts?.addEventListener?.("loadingdone", () => queueAtlasRepair(true));
}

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
  private headRule: HTMLSpanElement;
  /** Effets des règles de fenêtres (rules.toml) qui s'appliquent maintenant. */
  rules: RuleEffects = NO_EFFECTS;
  private rulesKey = "";
  readonly term: Terminal;
  readonly search = new SearchAddon();
  private fit = new FitAddon();
  private webgl: WebglAddon | null = null;
  private themeKey = "";
  /** Le GPU a perdu le contexte : on reste en rendu classique. */
  private glLost = false;
  private disposables: IDisposable[] = [];
  private resizeObserver: ResizeObserver;
  private fitQueued = false;
  private resizeTimer: number | undefined;
  private copyTimer: number | undefined;
  readonly blocks: CommandBlocks;
  /** Mode copie au clavier : curseur, début de sélection, sélection par lignes. */
  private copy: { cur: Pos; anchor: Pos | null; lines: boolean } | null = null;
  private copyHint: HTMLDivElement;
  /** Mode hints : étiquettes affichées, lettres déjà tapées, action choisie. */
  private hints: { items: { m: HintMatch; label: string; el: HTMLElement }[]; typed: string; action: HintAction; layer: HTMLDivElement } | null = null;
  private hintBar: HTMLDivElement;
  /** Début de la saisie (fin du prompt marquée par OSC 133;B), en coordonnées du tampon. */
  private inputStart: { x: number; y: number } | null = null;
  private ghost: HTMLSpanElement | null = null;
  private trail: HTMLCanvasElement | null = null;
  private trailFrom: { x: number; y: number } | null = null;
  private trailFrame = 0;
  /** Instants des derniers déplacements du curseur (pour ignorer les sorties en rafale). */
  private trailMoves: number[] = [];
  private ghostText = "";
  private ghostQueued = false;
  private reconnectTimer: number | undefined;
  private reconnectTries = 0;
  private startedAt = 0;
  /** Résolu au premier prompt du shell (ou après 4 s sans intégration). */
  private ready: Promise<void>;
  private markReady!: () => void;
  /** La session a l'intégration de prompt (voir whenReady). */
  private integrated = false;
  /** Dernière sortie reçue du shell (performance.now()). */
  private lastOutputAt = 0;

  sessionId: number | null = null;
  /**
   * Ce que le terminal renvoie au shell avant que le backend ait donné le
   * numéro de session. ConPTY demande la position du curseur (ESC[6n) dès son
   * lancement et n'affiche plus rien tant qu'il n'a pas la réponse : la jeter
   * laissait la fenêtre vide, sans prompt ni programme.
   */
  private pendingInput: ({ text: string } | { bytes: number[] })[] | null = null;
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
    this.headRule = h("span", { class: "ph-rule" });
    this.headRule.hidden = true;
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
      this.headRule,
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
    this.hintBar = h("div", { class: "copy-hint hint-bar" });
    this.hintBar.hidden = true;
    this.ready = new Promise((r) => (this.markReady = r));
    this.el = h("div", { class: "pane", "data-pane": String(this.id) }, this.head, termHost, this.badge, resize, this.copyHint, this.hintBar);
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
    if (cfg.main.general.gpu ?? true) this.enableWebgl();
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
      if (this.hints) {
        if (e.type === "keydown") this.hintKey(e);
        e.preventDefault();
        return false;
      }
      if (e.type === "keydown" && this.ghostText && this.acceptGhost(e)) {
        e.preventDefault();
        return false;
      }
      if (e.type !== "keydown") return true;
      return !this.host.handleKey(e);
    });

    this.disposables.push(
      this.term.onData((d) => this.onInput(d)),
      this.term.onBinary((d) => {
        const bytes = Array.from(d, (c) => c.charCodeAt(0) & 0xff);
        if (this.sessionId != null && !this.exited) void ipc.writeSessionBinary(this.sessionId, bytes);
        else this.pendingInput?.push({ bytes });
      }),
      // Les étiquettes ne suivent pas le texte : elles disparaissent s'il bouge.
      this.term.onScroll(() => this.exitHintMode()),
      this.term.onCursorMove(() => {
        this.queueGhost();
        this.cursorMoved();
      }),
      this.term.onWriteParsed(() => this.queueGhost()),
      this.term.onResize(() => this.exitHintMode()),
      this.term.onTitleChange((t) => {
        this.title = t;
        this.applyRules();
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
      this.term.parser.registerOscHandler(52, (data) => {
        const text = parseOsc52(data);
        if (text != null && text !== "") {
          this.host.copy(text);
        }
        return true;
      }),
      this.term.parser.registerOscHandler(6973, (data) => {
        const r = parseOsc6973(data);
        if (r) this.host.openProfile(this, r.profile);
        return true;
      }),
      this.term.parser.registerOscHandler(133, (data) => {
        const r = parseOsc133(data);
        if (r?.kind === "input") {
          const b = this.term.buffer.active;
          this.inputStart = { x: b.cursorX, y: b.baseY + b.cursorY };
          sharedHistory.refresh();
          this.queueGhost();
          return true;
        }
        if (r) {
          this.inputStart = null;
          this.hideGhost();
          this.lastExit = r.code;
          this.markReady();
          const done = this.blocks.onPrompt(r.code);
          this.applyRules();
          if (done) this.host.onCommandDone(this, done);
          this.host.onPaneChanged(this);
        }
        return true;
      }),
    );

    this.el.addEventListener("mousedown", () => {
      if (this.copy) this.exitCopyMode();
      if (this.hints) this.exitHintMode();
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
        glPanes.delete(this);
        addon.dispose();
        this.webgl = null;
        this.glLost = true;
        this.term.refresh(0, this.term.rows - 1);
      });
      this.term.loadAddon(addon);
      this.webgl = addon;
      // Une page de l'atlas partagé ajoutée ou fusionnée : les autres panneaux doivent se redessiner.
      addon.onAddTextureAtlasCanvas(() => queueAtlasRepair(false));
      addon.onRemoveTextureAtlasCanvas(() => queueAtlasRepair(false));
      addon.onChangeTextureAtlas(() => queueAtlasRepair(false));
      glPanes.add(this);
      watchAtlas();
    } catch (e) {
      console.warn("WebGL indisponible, rendu DOM utilisé", e);
      this.webgl = null;
    }
  }

  /** Redessine tout le panneau ; `clear` vide aussi l'atlas de glyphes (reconstruit aussitôt). */
  repaint(clear: boolean): void {
    if (!this.webgl || !this.el.isConnected) return;
    try {
      if (clear) this.webgl.clearTextureAtlas();
      else this.term.refresh(0, this.term.rows - 1);
    } catch (e) {
      console.warn("rafraîchissement WebGL", e);
    }
  }

  /** Active ou coupe le rendu WebGL à chaud. */
  private setGpu(on: boolean): void {
    if (on && !this.webgl) this.enableWebgl();
    else if (!on && this.webgl) {
      glPanes.delete(this);
      this.webgl.dispose();
      this.webgl = null;
      this.term.refresh(0, this.term.rows - 1);
    }
  }

  get renderer(): "webgl" | "dom" {
    return this.webgl ? "webgl" : "dom";
  }

  /**
   * Démarre le shell. `command` : à lancer au démarrage (disposition nommée) ;
   * renvoie `true` si le shell s'en charge lui-même, `false` s'il faut la
   * taper une fois le shell prêt.
   */
  async start(command: string | null = null): Promise<boolean> {
    this.fitNow();
    this.exited = false;
    this.exitCode = null;
    this.startedAt = Date.now();
    this.pendingInput = [];
    try {
      this.lastOutputAt = 0;
      const r = await ipc.spawnSession(this.requestedProfile, this.term.cols, this.term.rows, this.startCwd, (data) => {
        this.lastOutputAt = performance.now();
        this.term.write(data);
      }, command);
      this.integrated = r.integrated ?? false;
      this.sessionId = r.id;
      // Réponses du terminal arrivées pendant le lancement, dans l'ordre.
      for (const p of this.pendingInput ?? []) {
        if ("text" in p) void ipc.writeSession(r.id, p.text);
        else void ipc.writeSessionBinary(r.id, p.bytes);
      }
      this.pendingInput = null;
      this.pid = r.pid;
      this.profile = r.profile;
      this.requestedProfile = r.profile.id;
      this.applyConfig(this.host.config());
      this.host.onPaneChanged(this);
      return !!(command && r.ran_command);
    } catch (e) {
      this.pendingInput = null;
      this.exited = true;
      this.term.write(`\x1b[31mImpossible de démarrer le shell :\x1b[0m ${String(e)}\r\n`);
      this.term.write("\x1b[2mVérifiez profiles.toml (Ctrl+, ouvre le dossier de configuration).\x1b[0m\r\n");
      this.host.onPaneChanged(this);
    }
    return false;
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
    if (d === "\r") {
      this.blocks.onEnter();
      if (this.inputStart) sharedHistory.add(this.typedText() ?? this.blocks.runningCommand ?? "", this.cwd);
      this.inputStart = null;
      this.hideGhost();
      this.applyRules();
      window.setTimeout(() => {
        this.blocks.refreshCommand();
        this.applyRules();
      }, 150);
    }
    if (this.sessionId != null) void ipc.writeSession(this.sessionId, d);
    else this.pendingInput?.push({ text: d });
    this.host.onTyped(this, d);
  }

  /**
   * Attend que le shell soit prêt à recevoir une commande ; `false` s'il n'a
   * pas répondu à temps. Avec l'intégration, on attend son premier prompt (et
   * pas un délai fixe : plusieurs PowerShell qui démarrent ensemble sous
   * Windows dépassent facilement quelques secondes, et une commande tapée au
   * milieu de leur démarrage était perdue ou bloquait la fenêtre). Sans
   * intégration, on attend que le shell ait affiché quelque chose puis se taise.
   */
  async whenReady(): Promise<boolean> {
    if (this.integrated) {
      const timeout = new Promise<boolean>((r) => window.setTimeout(() => r(false), 30_000));
      return Promise.race([this.ready.then(() => true), timeout]);
    }
    const start = performance.now();
    while (performance.now() - start < 15_000) {
      if (this.exited) return false;
      if (this.lastOutputAt && performance.now() - this.lastOutputAt > 600) return true;
      await new Promise((r) => window.setTimeout(r, 100));
    }
    return !this.exited;
  }

  /** Message discret d'Aether dans le terminal (pas envoyé au shell). */
  note(text: string): void {
    this.term.write(`\r\n\x1b[2m${text}\x1b[0m\r\n`);
  }

  /** Envoie du texte brut au shell (diffusion depuis une autre fenêtre, disposition nommée). */
  send(data: string): void {
    if (this.sessionId != null && !this.exited) {
      if (data.endsWith("\r")) {
        this.blocks.onEnter(data.length > 1 ? data.slice(0, -1) : undefined);
        this.applyRules();
      }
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

  /** Texte d'une ligne du tampon et colonne de chaque caractère (les caractères larges prennent 2 cases). */
  private lineCells(y: number): { text: string; cols: number[] } | null {
    const line = this.term.buffer.active.getLine(y);
    if (!line) return null;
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
    return { text, cols };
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
          const cells = this.lineCells(y - 1);
          if (!cells) return callback(undefined);
          const { text, cols } = cells;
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

  // ---------------------------------------------------- suggestions grisées

  /** Texte tapé depuis la fin du prompt, si le curseur est au bout ; sinon null. */
  private typedText(): string | null {
    const st = this.inputStart;
    const b = this.term.buffer.active;
    if (!st || b.type !== "normal") return null;
    const cy = b.baseY + b.cursorY;
    if (cy < st.y || cy - st.y > 8) return null;
    let text = "";
    for (let y = st.y; y <= cy; y++) {
      const line = b.getLine(y);
      if (!line) return null;
      const from = y === st.y ? st.x : 0;
      const to = y === cy ? b.cursorX : this.term.cols;
      text += line.translateToString(false, from, to);
    }
    // Du texte après le curseur : on édite au milieu de la ligne, pas de suggestion.
    const after = b.getLine(cy)?.translateToString(true, b.cursorX) ?? "";
    return after.trim() ? null : text;
  }

  private queueGhost(): void {
    if (!this.inputStart || this.ghostQueued) {
      if (!this.inputStart && this.ghostText) this.hideGhost();
      return;
    }
    this.ghostQueued = true;
    requestAnimationFrame(() => {
      this.ghostQueued = false;
      this.renderGhost();
    });
  }

  /** Traînée du curseur ([effects] cursor_trail) quand il saute. */
  private cursorMoved(): void {
    const b = this.term.buffer.active;
    const to = { x: b.cursorX, y: b.cursorY };
    const from = this.trailFrom;
    this.trailFrom = to;
    const now = performance.now();
    this.trailMoves = this.trailMoves.filter((t) => now - t < 120);
    this.trailMoves.push(now);
    if (!from || !this.host.config().appearance.effects?.cursor_trail || this.copy || this.hints) return;
    // Une commande qui écrit beaucoup déplace le curseur sans arrêt : pas de traînée.
    if (this.trailMoves.length > 3 || b.viewportY !== b.baseY || !isJump(from, to)) return;
    if (document.documentElement.classList.contains("no-anim")) return;
    this.animateTrail(from, to);
  }

  private animateTrail(from: Pt, to: Pt): void {
    const screen = this.term.element?.querySelector<HTMLElement>(".xterm-screen");
    if (!screen) return;
    if (!this.trail) {
      this.trail = h("canvas", { class: "cursor-trail", "aria-hidden": "true" });
      screen.parentElement?.append(this.trail);
    }
    const c = this.trail;
    const dpr = window.devicePixelRatio || 1;
    const W = screen.clientWidth;
    const H = screen.clientHeight;
    if (c.width !== Math.round(W * dpr) || c.height !== Math.round(H * dpr)) {
      c.width = Math.round(W * dpr);
      c.height = Math.round(H * dpr);
    }
    Object.assign(c.style, { left: `${screen.offsetLeft}px`, top: `${screen.offsetTop}px`, width: `${W}px`, height: `${H}px` });
    const ctx = c.getContext("2d");
    if (!ctx) return;
    const cw = W / this.term.cols;
    const ch = H / this.term.rows;
    const color = this.theme(this.host.config()).terminal.cursor;
    const style = this.term.options.cursorStyle ?? "block";
    const box = (p: Pt): [number, number, number, number] =>
      style === "bar" ? [p.x * cw, p.y * ch, Math.max(2, cw * 0.18), ch] : style === "underline" ? [p.x * cw, p.y * ch + ch * 0.85, cw, ch * 0.15] : [p.x * cw, p.y * ch, cw, ch];
    const a = box(from);
    const z = box(to);
    const lerp = (u: number, v: number, k: number) => u + (v - u) * k;
    const start = performance.now();
    const duration = 150;
    cancelAnimationFrame(this.trailFrame);
    const frame = (now: number) => {
      const m = trailProgress((now - start) / duration);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, W, H);
      if (m.alpha <= 0) return;
      const head = a.map((v, i) => lerp(v, z[i], m.head)) as [number, number, number, number];
      const tail = a.map((v, i) => lerp(v, z[i], m.tail)) as [number, number, number, number];
      const hull = convexHull([...corners(...head), ...corners(...tail)]);
      ctx.globalAlpha = 0.55 * m.alpha;
      ctx.fillStyle = color;
      ctx.beginPath();
      hull.forEach((p, i) => (i ? ctx.lineTo(p.x, p.y) : ctx.moveTo(p.x, p.y)));
      ctx.closePath();
      ctx.fill();
      this.trailFrame = requestAnimationFrame(frame);
    };
    this.trailFrame = requestAnimationFrame(frame);
  }

  private renderGhost(): void {
    const typed = this.copy || this.hints ? null : this.typedText();
    const rest = typed == null ? null : suggestFor(typed, sharedHistory.items, this.cwd);
    const b = this.term.buffer.active;
    const room = this.term.cols - b.cursorX;
    if (!rest || room < 2 || b.viewportY !== b.baseY) return this.hideGhost();
    const screen = this.term.element?.querySelector<HTMLElement>(".xterm-screen");
    if (!screen) return;
    if (!this.ghost) {
      this.ghost = h("span", { class: "ghost-suggest", "aria-hidden": "true" });
      screen.parentElement?.append(this.ghost);
    }
    const cw = screen.clientWidth / this.term.cols;
    const ch = screen.clientHeight / this.term.rows;
    const t = this.theme(this.host.config());
    const g = this.ghost;
    g.textContent = rest.length > room ? `${rest.slice(0, room - 1)}…` : rest;
    Object.assign(g.style, {
      left: `${screen.offsetLeft + b.cursorX * cw}px`,
      top: `${screen.offsetTop + b.cursorY * ch}px`,
      height: `${ch}px`,
      lineHeight: `${ch}px`,
      fontFamily: this.term.options.fontFamily ?? "",
      fontSize: `${this.term.options.fontSize}px`,
      color: t.syntax.comment ?? t.terminal.bright_black,
    });
    // Une fois la police posée : chaque caractère prend exactement une case.
    g.style.letterSpacing = `${cw - this.charWidth(g)}px`;
    this.ghostText = rest;
  }

  /** Largeur naturelle d'un caractère de la police (pour caler la suggestion sur la grille). */
  private charW = 0;
  private charWidth(g: HTMLElement): number {
    if (!this.charW) {
      const probe = h("span", { style: "position:absolute;visibility:hidden;white-space:pre;letter-spacing:0" }, "MMMMMMMMMM");
      probe.style.fontFamily = g.style.fontFamily;
      probe.style.fontSize = g.style.fontSize;
      document.body.append(probe);
      this.charW = probe.getBoundingClientRect().width / 10;
      probe.remove();
    }
    return this.charW;
  }

  private hideGhost(): void {
    this.ghostText = "";
    this.ghost?.remove();
    this.ghost = null;
  }

  /** → ou Fin : toute la suggestion ; Ctrl+→ ou Alt+F : le mot suivant. */
  private acceptGhost(e: KeyboardEvent): boolean {
    const all = (e.key === "ArrowRight" || e.key === "End") && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey;
    const word = (e.key === "ArrowRight" && e.ctrlKey && !e.altKey) || (e.altKey && !e.ctrlKey && e.code === "KeyF");
    if (!all && !word) return false;
    const text = all ? this.ghostText : firstWord(this.ghostText);
    this.hideGhost();
    if (this.sessionId != null && !this.exited) {
      void ipc.writeSession(this.sessionId, text);
      this.host.onTyped(this, text);
    }
    return true;
  }

  // ----------------------------------------------------------- mode hints

  get hinting(): boolean {
    return this.hints != null;
  }

  /** Étiquette chaque URL, chemin, hash, IP… visible ; les lettres tapées choisissent. */
  async enterHintMode(): Promise<void> {
    if (this.hints) return this.exitHintMode();
    if (this.copy) this.exitCopyMode();
    const b = this.term.buffer.active;
    const rows = Array.from({ length: this.term.rows }, (_, i) => this.lineCells(b.viewportY + i) ?? { text: "", cols: [] });
    let found = findHints(rows.map((r) => r.text));
    // Les chemins ne sont gardés que s'ils existent (comme les liens au Ctrl+clic).
    const paths = found.filter((m) => m.kind === "path");
    if (paths.length) {
      const wsl = !!wslRoot(this.profile);
      const res = await ipc.resolvePaths(wsl ? null : this.cwd, paths.map((p) => this.hostPath(p.target))).catch(() => paths.map(() => null));
      const ok = new Set(paths.filter((_, i) => res[i]));
      paths.forEach((p, i) => (p.target = res[i] ?? p.target));
      found = found.filter((m) => m.kind !== "path" || ok.has(m));
    }
    if (!found.length) {
      this.host.notice("Rien à étiqueter à l'écran (liens, chemins, hash, IP…)");
      return;
    }
    const screen = this.term.element?.querySelector<HTMLElement>(".xterm-screen");
    if (!screen) return;
    const cw = screen.clientWidth / this.term.cols;
    const ch = screen.clientHeight / this.term.rows;
    const layer = h("div", { class: "hint-layer" });
    layer.style.left = `${screen.offsetLeft}px`;
    layer.style.top = `${screen.offsetTop}px`;
    layer.style.width = `${screen.clientWidth}px`;
    layer.style.height = `${screen.clientHeight}px`;
    const names = labels(found.length);
    const items = found.map((m, i) => {
      const cols = rows[m.row].cols;
      const x0 = cols[m.start] ?? 0;
      const x1 = (cols[m.end - 1] ?? x0) + 1;
      const mark = h("span", { class: `hint-mark k-${m.kind}` });
      Object.assign(mark.style, { left: `${x0 * cw}px`, top: `${m.row * ch}px`, width: `${(x1 - x0) * cw}px`, height: `${ch}px` });
      const tag = h("span", { class: "hint-tag" }, names[i]);
      Object.assign(tag.style, { left: `${x0 * cw}px`, top: `${m.row * ch}px`, height: `${ch}px`, lineHeight: `${ch}px` });
      const el = h("span", {}, mark, tag);
      layer.append(el);
      return { m, label: names[i], el };
    });
    screen.parentElement?.append(layer);
    this.hints = { items, typed: "", action: "copy", layer };
    this.el.classList.add("hint-mode");
    this.hintBar.hidden = false;
    this.renderHintBar();
  }

  exitHintMode(): void {
    if (!this.hints) return;
    this.hints.layer.remove();
    this.hints = null;
    this.el.classList.remove("hint-mode");
    this.hintBar.hidden = true;
  }

  private renderHintBar(): void {
    const st = this.hints;
    if (!st) return;
    this.hintBar.replaceChildren(
      h("b", {}, "HINTS"),
      `${st.items.length} élément${st.items.length > 1 ? "s" : ""} · lettres : `,
      h("b", { class: "hint-action" }, ACTION_LABEL[st.action]),
      " · Tab : changer d'action · Maj+lettres : ouvrir · Échap",
    );
    for (const it of st.items) {
      const match = it.label.startsWith(st.typed);
      it.el.hidden = !match;
      const tag = it.el.querySelector<HTMLElement>(".hint-tag");
      if (tag && match) tag.replaceChildren(h("i", {}, st.typed), it.label.slice(st.typed.length));
    }
  }

  private hintKey(e: KeyboardEvent): void {
    const st = this.hints!;
    const k = e.key;
    if (["Shift", "Control", "Alt", "Meta"].includes(k)) return;
    if (k === "Escape") return this.exitHintMode();
    if (k === "Tab") {
      st.action = HINT_ACTIONS[(HINT_ACTIONS.indexOf(st.action) + (e.shiftKey ? HINT_ACTIONS.length - 1 : 1)) % HINT_ACTIONS.length];
      return this.renderHintBar();
    }
    if (k === "Backspace") {
      st.typed = st.typed.slice(0, -1);
      return this.renderHintBar();
    }
    if (!/^[a-zA-Z]$/.test(k) || e.ctrlKey || e.metaKey || e.altKey) return;
    const typed = st.typed + k.toLowerCase();
    const left = st.items.filter((it) => it.label.startsWith(typed));
    if (!left.length) return; // lettre sans étiquette : ignorée
    st.typed = typed;
    const hit = left.find((it) => it.label === typed);
    if (!hit) return this.renderHintBar();
    const action = e.shiftKey ? "open" : st.action;
    this.exitHintMode();
    this.useHint(hit.m, action);
  }

  private useHint(m: HintMatch, action: HintAction): void {
    if (action === "open" && canOpen(m.kind)) {
      const done = m.kind === "url" ? ipc.openUrl(m.target) : ipc.openPath(m.target, m.line, m.col);
      done.catch((err) => this.host.notice(String(err), "error"));
      return;
    }
    if (action === "insert") {
      this.write(m.text);
      return;
    }
    this.host.copy(m.text);
    this.host.notice(action === "open" ? `Copié (ne s'ouvre pas) : ${m.text}` : `Copié : ${m.text}`);
  }

  // ----------------------------------------------------------- mode copie

  get copying(): boolean {
    return this.copy != null;
  }

  enterCopyMode(): void {
    if (this.copy) return this.exitCopyMode();
    this.exitHintMode();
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
    this.hintBar = h("div", { class: "copy-hint hint-bar" });
    this.hintBar.hidden = true;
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
    this.applyRules();
    this.host.onPaneChanged(this);
  }

  // ------------------------------------------------- règles de fenêtres

  /** Profil, dossier, commande en cours, titre et hôte SSH de la fenêtre. */
  facts(): PaneFacts {
    const command = this.blocks.runningCommand;
    const ssh = this.profile?.kind === "ssh" ? sshHostOf(this.profile.args) : sshHostOfCommand(command);
    return { profile: this.profile?.id ?? null, cwd: this.cwd, command, title: this.title, ssh };
  }

  /** Recalcule les effets ; vrai si le thème ou la taille du texte changent. */
  private updateRules(cfg: Config): boolean {
    const fx = ruleEffects(cfg.rules ?? [], this.facts());
    const key = JSON.stringify(fx);
    if (key === this.rulesKey) return false;
    const deep = fx.theme !== this.rules.theme || fx.font_size !== this.rules.font_size;
    this.rules = fx;
    this.rulesKey = key;
    const st = this.el.style;
    this.el.classList.toggle("rule-border", !!fx.border);
    this.el.classList.toggle("rule-tint", !!fx.tint);
    if (fx.border) st.setProperty("--rule-border", fx.border);
    else st.removeProperty("--rule-border");
    if (fx.tint) st.setProperty("--rule-tint", fx.tint);
    else st.removeProperty("--rule-tint");
    st.opacity = fx.opacity != null ? String(fx.opacity) : "";
    this.headRule.hidden = !fx.label;
    this.headRule.textContent = fx.label ?? "";
    this.headRule.title = fx.names.length ? `Règle${fx.names.length > 1 ? "s" : ""} : ${fx.names.join(", ")}` : "";
    return deep;
  }

  /** Les faits ont changé (commande lancée ou finie, dossier, titre). */
  applyRules(): void {
    const cfg = this.host.config();
    if (this.updateRules(cfg)) this.applyConfig(cfg);
  }

  private theme(cfg: Config): Theme {
    const ruled = this.rules.theme && cfg.themes[this.rules.theme] ? this.rules.theme : null;
    const id = ruled ?? this.profile?.theme ?? cfg.appearance.theme;
    return cfg.themes[id] ?? cfg.themes[cfg.appearance.theme];
  }

  applyConfig(cfg: Config): void {
    this.updateRules(cfg);
    this.setGpu((cfg.main.general.gpu ?? true) && !this.glLost);
    this.charW = 0;
    const t = this.theme(cfg);
    const base = this.rules.font_size ?? this.profile?.font_size ?? cfg.appearance.font.size;
    const o = this.term.options;
    o.fontFamily = cfg.appearance.font.family;
    o.fontSize = Math.max(6, Math.min(72, base + this.fontDelta));
    o.lineHeight = cfg.appearance.font.line_height;
    o.fontWeight = cfg.appearance.font.weight as never;
    o.fontWeightBold = cfg.appearance.font.weight_bold as never;
    o.cursorStyle = cfg.appearance.cursor.style;
    o.cursorBlink = cfg.appearance.cursor.blink;
    o.scrollback = cfg.main.general.scrollback;
    // xterm 6 ne comprend pas le mot « transparent » ici et retombe sur du blanc :
    // d'où la fine ligne blanche à droite du terminal. Couleur à alpha nul.
    // Le thème n'est réappliqué que s'il a changé : chaque affectation fait
    // reconstruire l'atlas de glyphes WebGL (et ceci tourne à chaque commande).
    const theme = { ...xtermTheme(t), overviewRulerBorder: "#00000000" };
    const themeKey = JSON.stringify(theme);
    if (themeKey !== this.themeKey) {
      this.themeKey = themeKey;
      o.theme = theme;
    }
    // Thème propre au profil : le fond du panneau suit ce thème.
    if (t !== cfg.themes[cfg.appearance.theme]) {
      const a = effectiveOpacity(cfg, t);
      this.el.style.setProperty("--pane-bg", rgba(solidHex(t.terminal.background) ?? "#1e1e2e", a));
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

  /** Lignes visibles, en texte brut (miniatures de la vue d'ensemble). */
  snapshot(maxRows = 60): string[] {
    const b = this.term.buffer.active;
    const rows = Math.min(this.term.rows, maxRows);
    const start = b.viewportY + this.term.rows - rows;
    const out: string[] = [];
    for (let i = 0; i < rows; i++) out.push(b.getLine(start + i)?.translateToString(true) ?? "");
    while (out.length && out[out.length - 1] === "") out.pop();
    return out;
  }

  get displayTitle(): string {
    return this.title || this.profile?.name || "Terminal";
  }

  /** Couleurs du thème changées : les barres des blocs suivent. */
  recolorBlocks(): void {
    this.blocks.recolor();
  }

  dispose(): void {
    cancelAnimationFrame(this.trailFrame);
    this.trail?.remove();
    this.exitHintMode();
    this.hideGhost();
    this.resizeObserver.disconnect();
    clearTimeout(this.resizeTimer);
    clearTimeout(this.copyTimer);
    clearTimeout(this.reconnectTimer);
    this.blocks.dispose();
    if (this.sessionId != null) void ipc.killSession(this.sessionId);
    this.sessionId = null;
    for (const d of this.disposables) d.dispose();
    const gl = glPanes.delete(this);
    this.term.dispose();
    this.el.remove();
    // L'atlas partagé a pu perdre un utilisateur : les autres se redessinent.
    if (gl) queueAtlasRepair(false);
  }
}
