// Espace de travail : onglets, panneaux divisés, barres, raccourcis.

import { getCurrentWindow } from "@tauri-apps/api/window";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import type { ActionId } from "./actions";
import * as ipc from "./ipc";
import { KeyMap, prettyChord } from "./keys";
import {
  allPanes,
  arranged,
  layoutRects,
  clampRatio,
  cascade,
  cycle,
  flatten,
  groupInto,
  leaf,
  leafOf,
  mapIds,
  moveItem,
  movePane,
  neighbor,
  panes as paneOrder,
  removePane,
  sanitize,
  showInStack,
  toGrid,
  splitPane,
  swapPanes,
  ungroup,
  type Arrangement,
  type Dir,
  type Direction,
  type LayoutNode,
  type Rect,
} from "./layout";
import { formatDuration, type Block, type Finished } from "./blocks";
import { slug } from "./gridedit";
import { themeFromImage } from "./wallpaper";
import { LookPanel } from "./look";
import { Overview, type OverviewHost, type OverviewSpace } from "./overview";
import { Palette, type PaletteItem } from "./palette";
import { TerminalPane, type PaneHost } from "./pane";
import type { PaneFacts } from "./rules";
import { SearchBar } from "./search";
import { Studio, type StudioLook } from "./studio";
import { applyAppearance, effectiveEffect, effectiveOpacity, isTiling } from "./theme";
import type { CellDef, Config, ConfigError, GridNode, LayoutDef, MonitorInfo, Profile, StatePayload, Theme, WorkspaceDef } from "./types";
import { confirmDialog, formDialog, h, infoDialog, popupMenu, toast } from "./ui";

/** Nombre de cases d'un arbre de grille. */
function countCells(n: GridNode): number {
  return n.type === "cell" ? 1 : countCells(n.a) + countCells(n.b);
}



interface Tab {
  id: number;
  root: LayoutNode;
  panes: Map<number, TerminalPane>;
  active: number;
  /** Panneau actif précédent (Alt+O). */
  last: number | null;
  /** Panneau affiché seul (Alt+Z), ou null. */
  zoomed: number | null;
  /** Fenêtres détachées du groupe et leur position dans l'onglet. */
  floating: Map<number, Rect>;
  /**
   * Mode libre (Alt+V) : toutes les fenêtres sont détachées et se placent où
   * l'on veut. L'arbre `root` garde leur ordre pour pouvoir les regrouper.
   */
  free: boolean;
  /** Position avant « plein onglet » (double-clic sur l'en-tête en mode libre). */
  restore: Map<number, Rect>;
  /** Disposition de l'espace (Alt+A pour changer). */
  arrangement: Arrangement;
  /** Part de la grande fenêtre en disposition « master ». */
  masterRatio: number;
  /** Ce qui est tapé dans une fenêtre part dans toutes (Alt+Shift+B). */
  broadcast: boolean;
  view: HTMLDivElement;
}

/** Fenêtre rangée dans le groupe (et non détachée seule), même cachée dans des onglets. */
function inTree(tab: Tab, id: number): boolean {
  return allPanes(tab.root).includes(id);
}

/** Session enregistrée (session.json) : disposition et dossiers, pas le contenu. */
interface SavedPane {
  profile: string | null;
  cwd: string | null;
}
interface SavedTab {
  root: LayoutNode;
  panes: Record<string, SavedPane>;
  active: number;
  floating: [number, Rect][];
  free: boolean;
  arrangement: Arrangement;
  masterRatio: number;
}
interface SavedSession {
  version: 1;
  active: number;
  tabs: SavedTab[];
}

const sleep = (ms: number) => new Promise((r) => window.setTimeout(r, ms));

let floatZ = 10;

let nextTabId = 1;

export class App implements PaneHost {
  private state!: StatePayload;
  private theme!: Theme;
  private keys = new KeyMap();
  private tabs: Tab[] = [];
  private activeTab = -1;
  private palette = new Palette();
  private searchBar = new SearchBar();
  private studio = new Studio({
    config: () => this.state.snapshot.config,
    preview: (theme, look) => this.studioPreview(theme, look),
  });
  /** Configuration d'essai du Studio, appliquée en direct tant qu'il est ouvert. */
  private previewCfg: Config | null = null;
  private look = new LookPanel(this);
  private overview = new Overview(this.overviewHost());
  private pendingExits = new Map<number, number | null>();
  /** Fenêtre spéciale (Alt+²) : un espace à part, par-dessus les autres. */
  private scratch: Tab | null = null;
  private scratchShown = false;
  private scratchBox = h("div", { class: "scratchpad", "aria-hidden": "true" });
  private wallpaperEl = h("div", { id: "wallpaper", "aria-hidden": "true" });
  private wallpaperKey = "";
  private wallpaperUrl: string | null = null;
  private saveTimer: number | undefined;
  /** Faux tant que la session n'est pas restaurée (rien à enregistrer avant). */
  private sessionReady = false;
  private errors: ConfigError[] = [];
  private win = getCurrentWindow();

  private topbar = document.getElementById("topbar") as HTMLDivElement;
  private miniBar = document.getElementById("win-mini") as HTMLDivElement;
  /** La fenêtre occupe tout l'écran (agrandie ou plein écran). */
  private screenFilling = false;
  private tabStrip = document.getElementById("tabs") as HTMLDivElement;
  private workspace = document.getElementById("workspace") as HTMLDivElement;
  private statusbar = document.getElementById("statusbar") as HTMLDivElement;

  // ---------------------------------------------------------- démarrage

  async init(): Promise<void> {
    document.body.prepend(this.wallpaperEl);
    document.body.append(this.scratchBox);
    this.state = await ipc.getState();
    this.errors = this.state.errors;
    this.applyState();
    this.wireChrome();

    await ipc.onSessionExit(({ id, code }) => {
      const pane = this.findPaneBySession(id);
      if (pane) pane.markExited(code);
      else this.pendingExits.set(id, code);
    });
    await ipc.onConfigChanged((p) => {
      this.state = p;
      this.previewCfg = null;
      this.errors = p.errors;
      this.applyState();
      // Le panneau Apparence montre déjà le changement : pas de notification à chaque clic.
      if (!this.look.open) toast("Configuration rechargée", "success", 1800);
    });
    // Distributions WSL détectées après l'ouverture : mise à jour silencieuse.
    await ipc.onProfilesChanged((p) => {
      this.state = { ...p, errors: this.errors };
      this.renderTabs();
    });
    await ipc.onConfigError((errs) => {
      this.errors = errs;
      this.renderStatus();
      toast(`Configuration invalide (${errs.length} erreur${errs.length > 1 ? "s" : ""}) : l'ancienne reste active.`, "error", 5000);
    });

    // Raccourcis hors terminal (palette fermée, focus sur la barre, etc.).
    document.addEventListener("keydown", (e) => {
      if (e.defaultPrevented) return; // déjà traité par le terminal
      if (this.palette.open || document.querySelector(".overlay")) return;
      if ((e.target as HTMLElement)?.closest?.(".searchbar")) return;
      if (this.handleKey(e)) e.preventDefault();
    });
    document.addEventListener("aether:overlay-closed", () => this.activePane()?.focus());

    await this.win.onCloseRequested(async (event) => {
      await this.saveSession();
      const live = this.allPanes().filter((p) => p.alive).length;
      if (live > 0 && this.config().main.general.confirm_close) {
        event.preventDefault();
        const ok = await confirmDialog("Quitter Aether ?", `${live} shell${live > 1 ? "s sont" : " est"} encore en cours d'exécution et ${live > 1 ? "seront arrêtés" : "sera arrêté"}.`, "Quitter");
        if (ok) await this.win.destroy();
      }
    });
    // Le dossier de chaque fenêtre change souvent : on enregistre aussi en partant.
    window.addEventListener("beforeunload", () => void this.saveSession());

    window.addEventListener("resize", () => this.allPanes().forEach((p) => p.queueFit()));

    // Heure de la barre en capsules.
    const clock = document.getElementById("bar-clock");
    const tick = () => {
      if (!clock) return;
      const d = new Date();
      const time = d.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
      clock.textContent = `${time} | ${d.toLocaleDateString("fr-FR", { day: "numeric", month: "long" })}`;
    };
    tick();
    window.setInterval(tick, 10_000);


    if (this.errors.length) {
      toast("Configuration invalide : valeurs par défaut utilisées. Voir la barre d'état.", "error", 6000);
    }
    // Démarrage : la disposition choisie (main.toml › [startup] layout), sinon la session.
    const st = this.config().main.startup;
    const boot = !st.only_at_boot || this.state.launched_at_boot;
    const startLayout = boot && st.layout ? this.config().layouts.find((l) => l.id === st.layout) : undefined;
    let opened = false;
    if (startLayout) {
      try {
        await this.openLayout(startLayout, true);
        opened = this.tabs.length > 0;
      } catch (e) {
        toast(`Disposition de démarrage « ${st.layout} » : ${e}`, "error", 6000);
      }
    }
    if (!opened) {
      const restored = this.config().main.session.restore && (await this.restoreSession());
      if (!restored) await this.newTab(null);
    }
    this.sessionReady = true;
  }

  private micaWarned = false;

  private applyState(): void {
    const cfg = this.config();
    this.theme = applyAppearance(cfg);
    // Opacité basse réglée à la main avec Mica : rien ne se verrait, on prévient une fois.
    if (!this.micaWarned && this.effectiveEffect() === "mica" && effectiveOpacity(cfg, this.theme) < 0.9) {
      this.micaWarned = true;
      toast("Transparence invisible : l'effet Mica est un fond opaque. Ctrl+Shift+A › Effet aucun (ou acrylique).", "info", 8000);
    }
    this.keys.set(cfg.keybindings);
    // Bureau en tuiles : rien autour des fenêtres, comme sous Arch/Hyprland.
    const tiling = isTiling(cfg);
    this.statusbar.hidden = tiling || !cfg.main.statusbar.enabled;
    this.applyTopbar();
    for (const p of this.allPanes()) {
      p.applyConfig(cfg);
      p.recolorBlocks();
    }
    const anim = cfg.animations;
    document.body.dataset.animWin = anim.enabled ? anim.windows : "none";
    document.body.dataset.animWs = anim.enabled ? anim.workspaces : "none";
    void this.applyWallpaper();
    this.renderTabs();
    this.renderStatus();
    this.look?.refresh();
  }

  // ------------------------------------------------------- fond d'écran

  /** Image de fond de appearance.toml, derrière les fenêtres. */
  private async applyWallpaper(): Promise<void> {
    const bg = this.config().appearance.background;
    const el = this.wallpaperEl;
    el.style.setProperty("--wp-blur", `${bg.blur}px`);
    el.style.setProperty("--wp-dim", String(bg.dim));
    el.dataset.fit = bg.fit;
    if (bg.image === this.wallpaperKey) return;
    this.wallpaperKey = bg.image;
    if (this.wallpaperUrl) URL.revokeObjectURL(this.wallpaperUrl);
    this.wallpaperUrl = null;
    el.style.removeProperty("--wp-image");
    el.classList.remove("on");
    document.documentElement.classList.remove("has-wallpaper");
    if (!bg.image) return;
    try {
      const bytes = await ipc.wallpaper();
      if (!bytes.length || this.wallpaperKey !== bg.image) return;
      this.wallpaperUrl = URL.createObjectURL(new Blob([bytes as BlobPart]));
      el.style.setProperty("--wp-image", `url("${this.wallpaperUrl}")`);
      el.classList.add("on");
      document.documentElement.classList.add("has-wallpaper");
    } catch (e) {
      toast(`Image de fond : ${e}`, "error", 5000);
    }
  }

  async pickWallpaper(): Promise<void> {
    try {
      const p = await ipc.pickWallpaper();
      if (p) toast("Image de fond appliquée. Ctrl+Shift+A › Fond d'écran pour le flou ou un thème assorti.", "success", 3500);
    } catch (e) {
      toast(String(e), "error", 5000);
    }
  }

  /** Crée (ou met à jour) le thème « Fond d'écran » aux couleurs de l'image, et l'applique. */
  async themeFromWallpaper(): Promise<void> {
    if (!this.wallpaperUrl) {
      toast("Choisissez d'abord une image de fond (Ctrl+Shift+A › Fond d'écran).", "info", 3000);
      return;
    }
    const img = new Image();
    img.src = this.wallpaperUrl;
    await img.decode();
    const size = 96;
    const canvas = document.createElement("canvas");
    const scale = Math.min(1, size / Math.max(img.naturalWidth, img.naturalHeight));
    canvas.width = Math.max(1, Math.round(img.naturalWidth * scale));
    canvas.height = Math.max(1, Math.round(img.naturalHeight * scale));
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) return;
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    const pixels = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
    const theme = themeFromImage(pixels, this.theme);
    try {
      await ipc.saveTheme(theme, true);
      toast("Thème « Fond d'écran » créé et appliqué (themes/custom/fond-ecran.toml).", "success", 3500);
    } catch (e) {
      toast(String(e), "error", 5000);
    }
  }

  // ------------------------------------------------------------ PaneHost

  config(): Config {
    return this.previewCfg ?? this.state.snapshot.config;
  }

  /**
   * Studio : applique un thème et des réglages d'essai à toutes les fenêtres,
   * sans rien écrire. `null` revient à la vraie configuration.
   */
  private studioPreview(theme: Theme | null, look: StudioLook | null): void {
    if (!theme || !look) {
      if (!this.previewCfg) return;
      this.previewCfg = null;
      this.applyState();
      return;
    }
    const base = this.state.snapshot.config;
    const a = base.appearance;
    this.previewCfg = {
      ...base,
      main: { ...base.main, general: { ...base.main.general, gpu: look.gpu } },
      themes: { ...base.themes, [theme.id]: theme },
      appearance: {
        ...a,
        theme: theme.id,
        accent: "",
        font: { ...a.font, family: look.family, size: look.size, line_height: look.line_height, weight: look.weight },
        cursor: { ...a.cursor, style: look.cursor_style, blink: look.blink },
        window: { ...a.window, opacity: look.opacity, effect: look.effect, style: look.style, radius: look.radius, gap: look.gap, padding: look.padding, border_width: look.border_width },
        effects: { ...(a.effects ?? { crt: "off", cursor_trail: false }), crt: look.crt, cursor_trail: look.trail },
        background: look.clear_background ? { ...a.background, image: "" } : a.background,
      },
    };
    this.applyState();
  }
  windowsBuild(): number | null {
    return this.state.windows_build;
  }
  platform(): string {
    return this.state.platform;
  }

  onPaneFocus(pane: TerminalPane): void {
    const tab = this.tabOf(pane);
    if (!tab) return;
    if (tab.floating.has(pane.id)) pane.el.style.zIndex = String(++floatZ);
    if (tab.active !== pane.id) {
      tab.last = tab.active;
      tab.active = pane.id;
      this.markActivePane(tab);
      this.renderTabs();
      this.renderStatus();
    }
  }

  onPaneChanged(pane: TerminalPane): void {
    if (pane.sessionId != null && this.pendingExits.has(pane.sessionId)) {
      const code = this.pendingExits.get(pane.sessionId) ?? null;
      this.pendingExits.delete(pane.sessionId);
      pane.markExited(code);
      return;
    }
    const tab = this.tabOf(pane);
    if (tab) this.updateHeaders(tab);
    this.scheduleSave();
    if (tab && tab === this.cur()) {
      this.renderTabs();
      if (tab.active === pane.id) this.renderStatus();
    } else {
      this.renderTabs();
    }
  }

  onPaneCloseRequest(pane: TerminalPane): void {
    void this.closePane(pane, true);
  }

  copy(text: string): void {
    if (!text) return;
    writeText(text).catch((e) => toast(`Copie impossible : ${e}`, "error"));
  }

  paste(pane: TerminalPane): void {
    readText()
      .then((t) => {
        if (t) pane.write(t);
      })
      .catch(() => toast("Presse-papiers vide ou illisible", "info", 1500));
  }

  notice(text: string, kind: "info" | "error" | "success" = "info"): void {
    toast(text, kind, kind === "error" ? 5000 : kind === "success" ? 3000 : 1800);
  }

  /** OSC 6973 (aessh « w ») : une fenêtre à côté, avec un profil qui existe déjà. */
  openProfile(pane: TerminalPane, profileId: string): void {
    const profile = this.profiles().find((p) => p.id === profileId);
    if (!profile) {
      this.notice(`Profil « ${profileId} » inconnu : relancez Aether après avoir modifié ~/.ssh/config`, "error");
      return;
    }
    const tab = this.tabOf(pane);
    if (tab && tab !== this.cur()) return;
    if (tab && tab.active !== pane.id) this.focusPane(tab, pane.id);
    void this.split("row", profile.id);
  }

  openSearch(pane: TerminalPane): void {
    this.searchBar.toggle(pane, this.config().appearance.accent || this.theme.ui.accent);
  }

  /** Envoi à toutes les fenêtres de l'espace (Alt+Shift+B). */
  onTyped(pane: TerminalPane, data: string): void {
    const tab = this.tabOf(pane);
    if (!tab?.broadcast) return;
    for (const p of tab.panes.values()) if (p !== pane && p.alive) p.send(data);
  }

  /** Longue commande finie hors de vue : notification (ou message si Aether est devant). */
  onCommandDone(pane: TerminalPane, done: Finished): void {
    const n = this.config().main.notifications;
    // Règle « notify » : toujours, même courte et même sous les yeux.
    const forced = pane.rules.notify;
    if (!forced && (n.long_command <= 0 || done.durationMs < n.long_command * 1000)) return;
    const tab = this.tabOf(pane);
    const seen = document.hasFocus() && tab === this.cur() && tab?.active === pane.id;
    if (seen && !forced) return;
    const ok = done.code == null || done.code === 0;
    const what = done.command || "La commande";
    const title = `${ok ? "✓" : "✗"} ${what.length > 60 ? `${what.slice(0, 59)}…` : what}`;
    const where = tab === this.scratch ? "fenêtre spéciale" : `espace ${this.tabs.indexOf(tab!) + 1}`;
    const body = `${ok ? "Terminée" : `Échec (code ${done.code})`} en ${formatDuration(done.durationMs)} · ${where}${pane.cwd ? ` · ${pane.cwd}` : ""}`;
    if (!document.hasFocus()) ipc.notify(title, body).catch(() => {});
    else if (n.when_focused || forced) toast(`${title} — ${body}`, ok ? "success" : "error", 6000);
  }

  /** Clic sur la barre d'un bloc de commande dans la marge. */
  onBlockMenu(pane: TerminalPane, b: Block, e: MouseEvent): void {
    const items = [
      { label: "Copier la sortie", run: () => this.copy(pane.blocks.output(b)) },
      { label: "Copier la commande", run: () => this.copy(b.command) },
      { label: "Sélectionner la sortie", run: () => pane.blocks.selectOutput(b) },
    ];
    if (b.command) items.push({ label: `Relancer « ${b.command.length > 30 ? `${b.command.slice(0, 29)}…` : b.command} »`, run: () => pane.send(`${b.command}\r`) });
    popupMenu({ x: e.clientX, y: e.clientY }, items);
  }

  /** Clic droit sur l'en-tête (il n'y a pas de barre en bureau en tuiles). */
  onHeaderMenu(pane: TerminalPane, e: MouseEvent): void {
    const tab = this.tabOf(pane);
    if (!tab) return;
    this.onPaneFocus(pane);
    const loose = !tab.free && tab.floating.has(pane.id);
    const chord = (a: string) => {
      const c = this.keys.chordFor(a);
      return c ? prettyChord(c) : "";
    };
    const order = paneOrder(tab.root);
    const pos = order.indexOf(pane.id);
    const items: { label: string; hint?: string; run: () => void }[] = [
      { label: tab.free ? "Regrouper toutes les fenêtres" : "Détacher toutes les fenêtres", hint: chord("pane.float.toggle"), run: () => this.run("pane.float.toggle") },
    ];
    if (!tab.free) items.push({ label: loose ? "Remettre dans le groupe" : "Détacher celle-ci seulement", hint: chord("pane.float.one"), run: () => this.run("pane.float.one") });
    if (!tab.free) items.push({ label: "Zoom", hint: chord("pane.zoom"), run: () => this.onHeaderZoom(pane) });
    if (!tab.free && inTree(tab, pane.id)) {
      const grouped = !!leafOf(tab.root, pane.id)?.stack;
      if (grouped) items.push({ label: "Sortir du groupe à onglets", hint: chord("group.toggle"), run: () => this.toggleGroup() });
      else if (paneOrder(tab.root).length > 1) items.push({ label: "Grouper en onglets avec la suivante", hint: chord("group.toggle"), run: () => this.toggleGroup() });
    }
    items.push({ label: tab.broadcast ? "Arrêter l'envoi à toutes les fenêtres" : "Taper dans toutes les fenêtres", hint: chord("pane.broadcast.toggle"), run: () => this.toggleBroadcast() });
    if (tab.free) items.push({ label: "Remplir l'onglet / revenir", run: () => this.onHeaderZoom(pane) });
    if (pos >= 0 && order.length > 1) {
      if (pos > 0) items.push({ label: "Mettre en première position", hint: chord("pane.moveto.1"), run: () => this.movePaneTo(tab, pane.id, 0) });
      if (pos < order.length - 1) items.push({ label: "Mettre en dernière position", run: () => this.movePaneTo(tab, pane.id, order.length - 1) });
    }
    items.push(
      { label: "Diviser à droite", hint: chord("pane.split.vertical"), run: () => this.run("pane.split.vertical") },
      { label: "Apparence…", hint: chord("appearance.menu"), run: () => this.run("appearance.menu") },
      { label: "Fermer", hint: chord("pane.close"), run: () => this.onHeaderClose(pane) },
    );
    popupMenu({ x: e.clientX, y: e.clientY }, items);
  }

  onHeaderClose(pane: TerminalPane): void {
    void this.closePane(pane, false);
  }

  onHeaderZoom(pane: TerminalPane): void {
    const tab = this.tabOf(pane);
    if (!tab) return;
    if (tab.free) {
      // Mode libre : double-clic = remplir l'onglet, puis revenir à sa place.
      const rect = tab.floating.get(pane.id);
      if (!rect) return;
      const before = tab.restore.get(pane.id);
      if (before) {
        Object.assign(rect, before);
        tab.restore.delete(pane.id);
      } else {
        tab.restore.set(pane.id, { ...rect });
        const v = tab.view.getBoundingClientRect();
        Object.assign(rect, { x: 0, y: 0, w: Math.round(v.width), h: Math.round(v.height) });
      }
      pane.el.style.zIndex = String(++floatZ);
      this.placeFloating(pane, rect);
      return;
    }
    if (tab.floating.has(pane.id) || tab.panes.size < 2) return;
    tab.active = pane.id;
    this.run("pane.zoom");
  }

  /** Tenir l'en-tête : déplace une fenêtre indépendante, ou détache une fenêtre du groupe. */
  onHeaderGrab(pane: TerminalPane, e: MouseEvent): void {
    const tab = this.tabOf(pane);
    if (!tab) return;
    const start = { x: e.clientX, y: e.clientY };
    let rect: Rect | null = tab.floating.get(pane.id) ?? null;
    // Fenêtre prise dans le groupe : la reposer sur une autre la met à sa place.
    const before = rect ? null : tab.root;
    let moving = false;
    let off = { x: 0, y: 0 };
    let target: TerminalPane | null = null;
    const setTarget = (t: TerminalPane | null) => {
      if (target === t) return;
      target?.el.classList.remove("drop-target");
      target = t;
      target?.el.classList.add("drop-target");
    };
    const move = (ev: MouseEvent) => {
      const view = tab.view.getBoundingClientRect();
      if (!moving) {
        if (Math.hypot(ev.clientX - start.x, ev.clientY - start.y) < 6) return;
        if (!rect) {
          const r = pane.el.getBoundingClientRect();
          const w = Math.max(320, Math.round(r.width * 0.75));
          const hgt = Math.max(200, Math.round(r.height * 0.75));
          rect = { x: ev.clientX - view.left - w / 2, y: ev.clientY - view.top - 16, w, h: hgt };
          if (paneOrder(tab.root).length < 2 && tab.floating.size === 0) {
            // Seule fenêtre de l'espace : elle passe en mode libre (Alt+V la remet en place).
            this.freeSingle(tab, pane, rect);
          } else if (paneOrder(tab.root).length < 2) {
            toast("Seule fenêtre du groupe : elle reste en place.", "info", 1800);
            stop();
            return;
          } else this.floatPane(tab, pane, rect);
        }
        off = { x: ev.clientX - view.left - rect.x, y: ev.clientY - view.top - rect.y };
        moving = true;
        pane.el.classList.add("dragging");
        document.body.classList.add("dragging-window");
      }
      rect!.x = Math.min(Math.max(ev.clientX - view.left - off.x, -rect!.w + 80), view.width - 80);
      rect!.y = Math.min(Math.max(ev.clientY - view.top - off.y, 0), view.height - 40);
      this.placeFloating(pane, rect!);
      // Reposer l'en-tête sur celui d'une fenêtre du groupe : elle y rentre.
      const under = document.elementFromPoint(ev.clientX, ev.clientY)?.closest(".pane-head")?.closest<HTMLElement>(".pane");
      const id = under ? Number(under.dataset.pane) : NaN;
      const t = tab.panes.get(id);
      setTarget(t && t !== pane && !tab.free && !tab.floating.has(id) ? t : null);
    };
    const stop = () => {
      document.removeEventListener("mousemove", move);
      document.removeEventListener("mouseup", up);
      pane.el.classList.remove("dragging");
      document.body.classList.remove("dragging-window");
    };
    let shiftDrop = false;
    const up = (ev: MouseEvent) => {
      shiftDrop = ev.shiftKey;
      stop();
      const t = target;
      setTarget(null);
      if (moving && t && shiftDrop) {
        // Maj en lâchant : la fenêtre rejoint le groupe à onglets de la cible.
        tab.floating.delete(pane.id);
        tab.root = groupInto(before ?? tab.root, t.id, pane.id);
        tab.active = pane.id;
        this.renderLayout(tab);
      } else if (moving && t) {
        if (before) {
          // Elle prend la position de la fenêtre visée (1 → 5, etc.).
          tab.floating.delete(pane.id);
          const to = paneOrder(before).indexOf(t.id);
          tab.root = movePane(before, pane.id, to);
          tab.active = pane.id;
          this.renderLayout(tab);
        } else this.regroup(tab, pane, t.id);
      }
      if (moving) tab.restore.delete(pane.id);
      pane.focus();
    };
    document.addEventListener("mousemove", move);
    document.addEventListener("mouseup", up);
  }

  onResizeGrab(pane: TerminalPane, e: MouseEvent): void {
    const tab = this.tabOf(pane);
    const rect = tab?.floating.get(pane.id);
    if (!tab || !rect) return;
    tab.restore.delete(pane.id);
    const start = { x: e.clientX, y: e.clientY, w: rect.w, h: rect.h };
    const move = (ev: MouseEvent) => {
      rect.w = Math.max(260, start.w + ev.clientX - start.x);
      rect.h = Math.max(150, start.h + ev.clientY - start.y);
      this.placeFloating(pane, rect);
    };
    const up = () => {
      document.removeEventListener("mousemove", move);
      document.removeEventListener("mouseup", up);
      document.body.classList.remove("resizing-col");
    };
    document.body.classList.add("resizing-col");
    document.addEventListener("mousemove", move);
    document.addEventListener("mouseup", up);
  }

  private placeFloating(pane: TerminalPane, r: Rect): void {
    Object.assign(pane.el.style, { left: `${r.x}px`, top: `${r.y}px`, width: `${r.w}px`, height: `${r.h}px` });
  }

  /** Sort une fenêtre de son groupe : elle devient indépendante et flotte au-dessus. */
  private floatPane(tab: Tab, pane: TerminalPane, rect: Rect): void {
    const rest = removePane(tab.root, pane.id);
    if (!rest) return;
    tab.root = rest;
    tab.floating.set(pane.id, rect);
    if (tab.zoomed === pane.id) tab.zoomed = null;
    pane.el.style.zIndex = String(++floatZ);
    this.renderLayout(tab);
  }

  /** Détache la seule fenêtre d'un espace : mode libre, comme Alt+V. */
  private freeSingle(tab: Tab, pane: TerminalPane, rect: Rect): void {
    tab.zoomed = null;
    tab.floating = new Map([[pane.id, rect]]);
    tab.restore.clear();
    tab.free = true;
    pane.el.style.zIndex = String(++floatZ);
    this.renderLayout(tab);
  }

  /** Remet une fenêtre indépendante dans le groupe, à côté de `beside`. */
  private regroup(tab: Tab, pane: TerminalPane, beside: number): void {
    if (!tab.floating.delete(pane.id)) return;
    tab.root = splitPane(tab.root, beside, pane.id, "row");
    tab.active = pane.id;
    this.renderLayout(tab);
    pane.focus();
  }

  /** Fenêtre du groupe près de laquelle ranger une fenêtre (la précédente, sinon la première). */
  private tiledAnchor(tab: Tab): number {
    const tiled = paneOrder(tab.root);
    return tab.last != null && tiled.includes(tab.last) ? tab.last : tiled[0];
  }

  /** Détache (ou regroupe) seulement la fenêtre active. */
  private floatOne(): void {
    const tab = this.cur();
    const pane = this.activePane();
    if (!tab || !pane) return;
    if (tab.free) {
      toast("Mode libre : toutes les fenêtres sont déjà détachées (Alt+V pour regrouper).", "info", 2200);
      return;
    }
    if (tab.floating.has(pane.id)) {
      this.regroup(tab, pane, this.tiledAnchor(tab));
      return;
    }
    const v = tab.view.getBoundingClientRect();
    const w = Math.round(v.width * 0.55);
    const hgt = Math.round(v.height * 0.55);
    const rect = { x: Math.round((v.width - w) / 2), y: Math.round((v.height - hgt) / 2), w, h: hgt };
    if (paneOrder(tab.root).length < 2) {
      if (tab.floating.size > 0) {
        toast("Seule fenêtre du groupe : ouvrez-en une autre (Alt+D) avant de la détacher.", "info", 2500);
        return;
      }
      this.freeSingle(tab, pane, rect);
      toast("Fenêtre détachée : tenez l'en-tête pour la déplacer, le coin pour la redimensionner. Alt+V pour la remettre.", "info", 3500);
      pane.focus();
      return;
    }
    this.floatPane(tab, pane, rect);
    pane.focus();
  }

  /**
   * Alt+V : détache toutes les fenêtres de l'onglet à l'endroit où elles sont,
   * pour les déplacer et les redimensionner librement ; Alt+V à nouveau les
   * regroupe dans l'ordre (que l'on change avec Alt+Shift+1…9).
   */
  private toggleFree(): void {
    const tab = this.cur();
    if (!tab) return;
    if (tab.free) {
      tab.free = false;
      tab.floating.clear();
      tab.restore.clear();
      this.renderLayout(tab);
      tab.panes.get(tab.active)?.focus();
      return;
    }
    if (tab.zoomed != null || allPanes(tab.root).length !== paneOrder(tab.root).length) {
      tab.zoomed = null;
      tab.root = flatten(tab.root);
      this.renderLayout(tab);
    }
    const view = tab.view.getBoundingClientRect();
    const gap = 4;
    const rects = new Map<number, Rect>();
    for (const id of paneOrder(tab.root)) {
      const r = tab.panes.get(id)!.el.getBoundingClientRect();
      rects.set(id, {
        x: Math.round(r.left - view.left + gap),
        y: Math.round(r.top - view.top + gap),
        w: Math.max(260, Math.round(r.width - 2 * gap)),
        h: Math.max(150, Math.round(r.height - 2 * gap)),
      });
    }
    // Les fenêtres déjà détachées gardent leur place et rejoignent l'ordre.
    for (const [id, r] of tab.floating) {
      if (inTree(tab, id)) continue;
      const order = paneOrder(tab.root);
      tab.root = splitPane(tab.root, order[order.length - 1], id, "row");
      rects.set(id, r);
    }
    tab.floating = rects;
    tab.restore.clear();
    tab.free = true;
    if (tab.panes.size === 1) toast("Fenêtre détachée : tenez l'en-tête pour la déplacer, le coin pour la redimensionner. Alt+V pour la remettre.", "info", 3500);
    this.renderLayout(tab);
    tab.panes.get(tab.active)?.focus();
  }

  /** Ce que la vue d'ensemble (Alt+E) montre et ce qu'elle peut faire. */
  private overviewHost(): OverviewHost {
    return {
      spaces: () => this.tabs.map((tab, i) => this.overviewSpace(tab, i)),
      aspect: () => {
        const r = this.workspace.getBoundingClientRect();
        return r.width > 0 && r.height > 0 ? r.width / r.height : 16 / 9;
      },
      go: (i) => {
        if (i !== this.activeTab) this.selectTab(i);
        this.flashWorkspace(i + 1);
      },
      goPane: (i, id) => {
        const tab = this.tabs[i];
        if (!tab) return;
        if (i !== this.activeTab) this.selectTab(i);
        this.focusPane(tab, id);
      },
      movePane: (id, from, to) => this.movePaneToTab(id, from, to),
      newSpace: () => void this.newTab(null),
    };
  }

  private overviewSpace(tab: Tab, i: number): OverviewSpace {
    const area = this.workspace.getBoundingClientRect();
    const W = area.width || 1;
    const H = area.height || 1;
    const rects = new Map<number, { x: number; y: number; w: number; h: number }>();
    if (tab.zoomed != null) rects.set(tab.zoomed, { x: 0, y: 0, w: 1, h: 1 });
    else if (!tab.free) for (const [id, r] of layoutRects(arranged(tab.root, tab.arrangement, tab.masterRatio))) rects.set(id, r);
    const floating = new Set<number>();
    if (tab.zoomed == null) {
      for (const [id, r] of tab.floating) {
        floating.add(id);
        rects.set(id, { x: r.x / W, y: r.y / H, w: r.w / W, h: r.h / H });
      }
    }
    const panes = [...rects]
      .filter(([id]) => tab.panes.has(id))
      .map(([id, rect]) => {
        const p = tab.panes.get(id)!;
        return {
          id,
          title: this.headTitle(p),
          rect,
          lines: p.snapshot(),
          active: id === tab.active,
          exited: p.exited,
          floating: floating.has(id),
          border: p.rules.border,
          label: p.rules.label,
        };
      });
    const first = tab.panes.get(tab.active) ?? [...tab.panes.values()][0];
    return { name: first ? first.displayTitle : "", active: i === this.activeTab, panes, hidden: tab.panes.size - panes.length };
  }

  /** Déplace une fenêtre vers un autre espace (`to` = nombre d'espaces : un nouvel espace). */
  private movePaneToTab(paneId: number, from: number, to: number): void {
    const src = this.tabs[from];
    const pane = src?.panes.get(paneId);
    if (!src || !pane || from === to) return;
    // Retrait de l'espace d'origine.
    src.panes.delete(paneId);
    src.floating.delete(paneId);
    src.restore.delete(paneId);
    if (src.zoomed === paneId) src.zoomed = null;
    if (inTree(src, paneId)) {
      const rest = removePane(src.root, paneId);
      if (rest) src.root = rest;
    }
    pane.el.classList.remove("floating");
    Object.assign(pane.el.style, { left: "", top: "", width: "", height: "", zIndex: "" });
    // Arrivée à côté de la fenêtre active de l'espace visé, ou dans un nouvel espace.
    let dst = this.tabs[to];
    if (!dst) {
      dst = this.makeTab(leaf(paneId), [pane], paneId);
      this.tabs.push(dst);
      this.workspace.append(dst.view);
    } else {
      dst.root = splitPane(dst.root, inTree(dst, dst.active) ? dst.active : this.tiledAnchor(dst), paneId, "row");
      dst.panes.set(paneId, pane);
      dst.last = dst.active;
      dst.active = paneId;
      dst.zoomed = null;
    }
    if (src.panes.size === 0) {
      src.view.remove();
      this.tabs.splice(this.tabs.indexOf(src), 1);
    } else {
      if (!src.panes.has(src.active)) src.active = this.tiledAnchor(src);
      if (src.last === paneId) src.last = null;
      this.renderLayout(src);
    }
    const index = this.tabs.indexOf(dst);
    this.renderLayout(dst);
    this.selectTab(index);
    pane.focus();
    this.flashWorkspace(index + 1, `fenêtre → espace ${index + 1}`);
  }

  /** Met une fenêtre à la position `to` (0 = première) de l'ordre du groupe. */
  private movePaneTo(tab: Tab, id: number, to: number): void {
    const order = paneOrder(tab.root);
    if (!order.includes(id)) {
      toast("Fenêtre détachée seule : remettez-la dans le groupe d'abord.", "info", 2000);
      return;
    }
    const target = Math.min(Math.max(0, to), order.length - 1);
    if (order.indexOf(id) === target) return;
    tab.root = movePane(tab.root, id, target);
    this.renderLayout(tab);
    tab.panes.get(tab.active)?.focus();
    this.flashWorkspace(target + 1, `fenêtre → ${target + 1}`);
  }

  private moveActiveTo(n: number): void {
    const tab = this.cur();
    if (tab) this.movePaneTo(tab, tab.active, n - 1);
  }

  /** Titre court de l'en-tête : les deux derniers dossiers. */
  private headTitle(p: TerminalPane): string {
    if (!p.cwd) return p.profile?.name ?? "~";
    const parts = p.cwd.split(/[\\/]/).filter(Boolean);
    if (parts.length <= 1) return p.cwd;
    return (parts.length > 2 ? "…/" : "") + parts.slice(-2).join("/");
  }

  private stackLabel(p: TerminalPane, i: number): string {
    return `${i + 1}  ${p.title && p.title !== p.profile?.name ? p.title : this.headTitle(p)}`;
  }

  private updateHeaders(tab: Tab): void {
    // Onglets des groupes : titre et dossier changent pendant que le shell travaille.
    for (const b of tab.view.querySelectorAll<HTMLElement>(".stack-tab")) {
      const p = tab.panes.get(Number(b.dataset.pane));
      const stack = p ? leafOf(tab.root, p.id)?.stack : null;
      if (!p || !stack) continue;
      const label = this.stackLabel(p, stack.indexOf(p.id));
      const span = b.querySelector(".st-title");
      if (span && span.textContent !== label) span.textContent = label;
      b.title = `${p.displayTitle}${p.cwd ? ` — ${p.cwd}` : ""} · clic du milieu : fermer`;
      b.classList.toggle("exited", p.exited);
    }
    const tiled = paneOrder(tab.root);
    for (const p of tab.panes.values()) {
      const i = tiled.indexOf(p.id);
      p.setHeader({
        title: this.headTitle(p),
        group: i >= 0 ? [i, tiled.length] : null,
        status: p.exited ? p.exitCode : p.lastExit,
      });
    }
  }

  /** Numéro d'espace affiché au centre une demi-seconde (il n'y a pas de barre). */
  private flashWorkspace(n: number, label?: string): void {
    if (!label && !isTiling(this.config())) return;
    document.querySelector(".ws-flash")?.remove();
    const el = h("div", { class: "ws-flash", role: "status", "aria-label": label ?? `espace ${n}` }, String(n));
    document.body.append(el);
    window.setTimeout(() => el.remove(), 700);
  }

  handleKey(e: KeyboardEvent): boolean {
    if (this.palette.open || this.studio.open || this.look.open || this.overview.open) return false;
    const action = this.keys.match(e);
    if (!action) return false;
    // Ctrl+Shift+C sans sélection : laisser passer au shell.
    if (action === "clipboard.copy" && !this.activePane()?.term.hasSelection()) return false;
    e.preventDefault();
    this.run(action as ActionId);
    return true;
  }

  // ------------------------------------------------------------- actions

  private readonly handlers: Record<ActionId, () => void | Promise<void>> = {
    "tab.new": () => this.newTab(null),
    "tab.close": () => this.closeTab(this.activeTab),
    "tab.next": () => {
      this.selectTab((this.activeTab + 1) % this.tabs.length);
      this.flashWorkspace(this.activeTab + 1);
    },
    "tab.prev": () => {
      this.selectTab((this.activeTab - 1 + this.tabs.length) % this.tabs.length);
      this.flashWorkspace(this.activeTab + 1);
    },
    "tab.goto.1": () => this.gotoTab(1),
    "tab.goto.2": () => this.gotoTab(2),
    "tab.goto.3": () => this.gotoTab(3),
    "tab.goto.4": () => this.gotoTab(4),
    "tab.goto.5": () => this.gotoTab(5),
    "tab.goto.6": () => this.gotoTab(6),
    "tab.goto.7": () => this.gotoTab(7),
    "tab.goto.8": () => this.gotoTab(8),
    "tab.goto.9": () => this.gotoTab(9),
    "tab.move.left": () => this.moveTab(-1),
    "tab.move.right": () => this.moveTab(1),
    "pane.split.horizontal": () => this.split("column"),
    "pane.split.vertical": () => this.split("row"),
    "pane.close": () => {
      const p = this.activePane();
      if (p) return this.closePane(p, false);
    },
    "pane.focus.next": () => this.focusCycle(1),
    "pane.focus.prev": () => this.focusCycle(-1),
    "pane.swap.next": () => this.swapNext(1),
    "pane.swap.prev": () => this.swapNext(-1),
    "pane.moveto.1": () => this.moveActiveTo(1),
    "pane.moveto.2": () => this.moveActiveTo(2),
    "pane.moveto.3": () => this.moveActiveTo(3),
    "pane.moveto.4": () => this.moveActiveTo(4),
    "pane.moveto.5": () => this.moveActiveTo(5),
    "pane.moveto.6": () => this.moveActiveTo(6),
    "pane.moveto.7": () => this.moveActiveTo(7),
    "pane.moveto.8": () => this.moveActiveTo(8),
    "pane.moveto.9": () => this.moveActiveTo(9),
    "pane.focus.left": () => this.focusDirection("left"),
    "pane.focus.right": () => this.focusDirection("right"),
    "pane.focus.up": () => this.focusDirection("up"),
    "pane.focus.down": () => this.focusDirection("down"),
    "pane.focus.last": () => {
      const tab = this.cur();
      if (tab?.last != null && tab.panes.has(tab.last)) this.focusPane(tab, tab.last);
    },
    "pane.focus.1": () => this.focusNumber(1),
    "pane.focus.2": () => this.focusNumber(2),
    "pane.focus.3": () => this.focusNumber(3),
    "pane.focus.4": () => this.focusNumber(4),
    "pane.focus.5": () => this.focusNumber(5),
    "pane.focus.6": () => this.focusNumber(6),
    "pane.focus.7": () => this.focusNumber(7),
    "pane.focus.8": () => this.focusNumber(8),
    "pane.focus.9": () => this.focusNumber(9),
    "pane.switcher": () => this.showSwitcher(),
    "pane.zoom": () => {
      const tab = this.cur();
      if (!tab || tab.panes.size < 2) return;
      if (tab.free) {
        const p = tab.panes.get(tab.active);
        if (p) this.onHeaderZoom(p);
        return;
      }
      tab.zoomed = tab.zoomed === tab.active ? null : tab.active;
      this.renderLayout(tab);
      tab.panes.get(tab.active)?.focus();
    },
    "pane.close.others": () => this.closeOthers(),
    "pane.float.toggle": () => this.toggleFree(),
    "pane.float.one": () => this.floatOne(),
    "palette.toggle": () => (this.palette.open ? this.palette.close() : this.showPalette()),
    "search.toggle": () => {
      const p = this.activePane();
      if (p) this.searchBar.toggle(p, this.config().appearance.accent || this.theme.ui.accent);
    },
    "clipboard.copy": () => {
      const p = this.activePane();
      if (p?.term.hasSelection()) {
        this.copy(p.term.getSelection());
        p.term.clearSelection();
      }
    },
    "clipboard.paste": () => {
      const p = this.activePane();
      if (p) this.paste(p);
    },
    "font.increase": () => this.activePane()?.zoom(1),
    "font.decrease": () => this.activePane()?.zoom(-1),
    "font.reset": () => this.activePane()?.zoom("reset"),
    "terminal.clear": () => this.activePane()?.term.clear(),
    "terminal.gpu.toggle": () => {
      const on = !(this.config().main.general.gpu ?? true);
      ipc
        .setAppearance([["general.gpu", on]])
        .then(() => toast(on ? "Rendu du texte : carte graphique (WebGL)" : "Rendu du texte : classique (sans GPU)", "info", 2200))
        .catch((e) => toast(String(e), "error"));
    },
    "config.open": () => ipc.openConfigDir().catch((e) => toast(String(e), "error")),
    "config.reload": () =>
      ipc.reloadConfig().catch((errs: ConfigError[]) => {
        this.errors = errs;
        this.renderStatus();
        this.showErrors();
      }),
    "window.toggle-fullscreen": async () => {
      await this.win.setFullscreen(!(await this.win.isFullscreen()));
    },
    "window.toggle-maximize": () => this.toggleMaximize(),
    "window.minimize": () => this.win.minimize(),
    "profile.menu": () => this.showPalette("profile"),
    "theme.menu": () => this.showPalette("theme"),
    "appearance.menu": () => (this.look.open ? this.look.close() : this.look.show()),
    "window.opacity.increase": () => this.stepOpacity(0.05),
    "window.opacity.decrease": () => this.stepOpacity(-0.05),
    "studio.open": () => this.studio.show(),
    "config.errors": () => this.showErrors(),
    "scratchpad.toggle": () => this.toggleScratch(),
    "layout.cycle": () => this.cycleArrangement(),
    "layout.menu": () => this.showLayouts(),
    "group.toggle": () => this.toggleGroup(),
    "group.next": () => this.stepGroup(1),
    "group.prev": () => this.stepGroup(-1),
    "pane.broadcast.toggle": () => this.toggleBroadcast(),
    "block.prev": () => {
      const p = this.activePane();
      if (p && !p.blocks.jump(-1)) toast("Pas de commande plus haut (il faut l'intégration du shell).", "info", 1800);
    },
    "block.next": () => {
      this.activePane()?.blocks.jump(1);
    },
    "block.copy.output": () => {
      const p = this.activePane();
      const b = p?.blocks.last;
      if (!p || !b) return toast("Aucune commande terminée dans cette fenêtre.", "info", 1800);
      const out = p.blocks.output(b);
      this.copy(out);
      toast(out ? `Sortie de « ${b.command || "la commande"} » copiée (${out.split("\n").length} ligne${out.includes("\n") ? "s" : ""})` : "La commande n'a rien affiché.", "success", 2000);
    },
    "block.select.output": () => {
      const p = this.activePane();
      const b = p?.blocks.last;
      if (p && b) p.blocks.selectOutput(b);
    },
    "copy.mode": () => this.activePane()?.enterCopyMode(),
    "hints.mode": () => void this.activePane()?.enterHintMode(),
    "workspace.overview": () => this.overview.toggle(),
    "wallpaper.pick": () => this.pickWallpaper(),
    "layout.save": () => this.saveLayoutDialog(),
    "layout.editor": () => this.look.show("layouts"),
    "rules.editor": () => this.look.show("rules"),
    "wallpaper.theme": () => this.themeFromWallpaper(),
  };

  run(action: ActionId): void {
    const handler = this.handlers[action];
    if (!handler) return;
    Promise.resolve(handler()).catch((e) => toast(`${action} : ${e}`, "error"));
  }

  // -------------------------------------------------------------- onglets

  /** Espace affiché : la fenêtre spéciale si elle est ouverte, sinon l'onglet actif. */
  private cur(): Tab | undefined {
    return this.scratchShown && this.scratch ? this.scratch : this.tabs[this.activeTab];
  }

  private allTabs(): Tab[] {
    return this.scratch ? [...this.tabs, this.scratch] : this.tabs;
  }

  private allPanes(): TerminalPane[] {
    return this.allTabs().flatMap((t) => [...t.panes.values()]);
  }

  private tabOf(pane: TerminalPane): Tab | undefined {
    return this.allTabs().find((t) => t.panes.has(pane.id));
  }

  private makeTab(root: LayoutNode, panes: TerminalPane[], active: number): Tab {
    const look = this.config().appearance.tiling;
    return {
      id: nextTabId++,
      root,
      panes: new Map(panes.map((p) => [p.id, p])),
      active,
      last: null,
      zoomed: null,
      floating: new Map(),
      free: false,
      restore: new Map(),
      arrangement: look.layout,
      masterRatio: look.master_ratio,
      broadcast: false,
      view: h("div", { class: "tab-view" }),
    };
  }

  private findPaneBySession(id: number): TerminalPane | undefined {
    return this.allPanes().find((p) => p.sessionId === id);
  }

  private activePane(): TerminalPane | undefined {
    const t = this.cur();
    return t?.panes.get(t.active);
  }

  async newTab(profileId: string | null, cwd: string | null = null): Promise<void> {
    this.hideScratch();
    const pane = new TerminalPane(this, profileId, cwd);
    const tab = this.makeTab(leaf(pane.id), [pane], pane.id);
    this.tabs.push(tab);
    this.workspace.append(tab.view);
    this.selectTab(this.tabs.length - 1);
    this.renderLayout(tab);
    await pane.start();
    pane.focus();
  }

  selectTab(index: number): void {
    if (index < 0 || index >= this.tabs.length) return;
    this.hideScratch(false);
    this.searchBar.close();
    const from = this.activeTab;
    this.activeTab = index;
    this.tabs.forEach((t, i) => t.view.classList.toggle("active", i === index));
    // Changement d'espace : glisse depuis la droite (espace suivant) ou la gauche.
    const view = this.tabs[index].view;
    view.classList.remove("ws-from-left", "ws-from-right");
    if (from >= 0 && from !== index && from < this.tabs.length) {
      void view.offsetWidth;
      view.classList.add(index > from ? "ws-from-right" : "ws-from-left");
    }
    this.scheduleSave();
    const tab = this.tabs[index];
    for (const p of tab.panes.values()) p.queueFit();
    this.renderTabs();
    this.renderStatus();
    tab.panes.get(tab.active)?.focus();
  }

  /** Espace n (onglet n) ; comme sous Hyprland, un espace vide est créé. */
  private async gotoTab(n: number): Promise<void> {
    if (n <= this.tabs.length) this.selectTab(n - 1);
    else await this.newTab(null);
    this.flashWorkspace(this.activeTab + 1);
  }

  private moveTab(step: number): void {
    const from = this.activeTab;
    const to = from + step;
    if (to < 0 || to >= this.tabs.length) return;
    this.tabs = moveItem(this.tabs, from, to);
    this.activeTab = to;
    this.renderTabs();
  }

  async closeTab(index: number, confirm = true): Promise<void> {
    const tab = this.tabs[index];
    if (!tab) return;
    const live = [...tab.panes.values()].filter((p) => p.alive).length;
    if (confirm && live > 0 && this.config().main.general.confirm_close) {
      const ok = await confirmDialog("Fermer l'onglet ?", `${live} shell${live > 1 ? "s" : ""} en cours d'exécution ${live > 1 ? "seront arrêtés" : "sera arrêté"}.`, "Fermer");
      if (!ok) return;
    }
    this.searchBar.close();
    for (const p of tab.panes.values()) p.dispose();
    tab.view.remove();
    this.tabs.splice(index, 1);
    if (this.tabs.length === 0) {
      await this.saveSession();
      await this.win.destroy();
      return;
    }
    this.activeTab = -1;
    this.selectTab(Math.min(index, this.tabs.length - 1));
  }

  // ------------------------------------------------------------- panneaux

  private async split(dir: Dir, profileId: string | null = null): Promise<void> {
    const tab = this.cur();
    const current = this.activePane();
    if (!tab || !current) return;
    // Le nouveau panneau reprend le profil et, si connu, le dossier courant.
    const pane = new TerminalPane(this, profileId ?? current.profile?.id ?? null, current.cwd);
    tab.panes.set(pane.id, pane);
    // Une nouvelle fenêtre rejoint toujours le groupe (même créée depuis une fenêtre indépendante).
    const anchor = inTree(tab, current.id) ? current.id : this.tiledAnchor(tab);
    tab.root = splitPane(tab.root, anchor, pane.id, dir);
    if (tab.free) {
      // Mode libre : la nouvelle fenêtre apparaît décalée de celle d'où elle vient.
      const v = tab.view.getBoundingClientRect();
      const from = tab.floating.get(current.id) ?? { x: 20, y: 20, w: Math.round(v.width * 0.5), h: Math.round(v.height * 0.5) };
      tab.floating.set(pane.id, cascade(from, { width: v.width, height: v.height }));
      pane.el.style.zIndex = String(++floatZ);
    }
    tab.last = tab.active;
    tab.active = pane.id;
    tab.zoomed = null;
    this.renderLayout(tab);
    await pane.start();
    pane.focus();
  }

  /** Animation de fermeture (fenêtres), puis on continue. */
  private async animateOut(pane: TerminalPane): Promise<void> {
    const a = this.config().animations;
    if (!a.enabled || a.windows === "none" || a.duration_ms === 0) return;
    pane.el.classList.remove("anim-in");
    pane.el.classList.add("anim-out");
    await sleep(Math.min(400, a.duration_ms));
  }

  async closePane(pane: TerminalPane, alreadyExited: boolean): Promise<void> {
    const tab = this.tabOf(pane);
    if (!tab) return;
    // Règle « confirm_close » (serveur de production…) : on demande d'abord.
    if (!alreadyExited && pane.alive && pane.rules.confirm_close) {
      const what = pane.rules.label ? `« ${pane.rules.label} » ` : "";
      const ok = await confirmDialog("Fermer cette fenêtre ?", `La fenêtre ${what}est protégée par une règle (${pane.rules.names.join(", ")}).`, "Fermer");
      if (!ok) return;
    }
    if (tab === this.scratch && tab.panes.size === 1) {
      pane.dispose();
      tab.view.remove();
      this.scratch = null;
      this.hideScratch();
      return;
    }
    if (tab.panes.size > 1) await this.animateOut(pane);
    if (tab.panes.size === 1) {
      if (alreadyExited) {
        // Dernier panneau d'un onglet dont le shell est terminé : on ferme sans confirmer.
        pane.dispose();
        tab.panes.clear();
        tab.view.remove();
        const idx = this.tabs.indexOf(tab);
        this.tabs.splice(idx, 1);
        if (this.tabs.length === 0) await this.win.destroy();
        else this.selectTab(Math.min(idx, this.tabs.length - 1));
        return;
      }
      // Fermer le panneau courant ferme son instance sans question : c'est
      // un geste explicite (Alt+Q). Seule la fermeture de la fenêtre demande.
      // En bureau en tuiles, comme « killactive » : pas de question non plus.
      return this.closeTab(this.tabs.indexOf(tab), this.tabs.length === 1 && !isTiling(this.config()));
    }
    this.searchBar.close();
    tab.restore.delete(pane.id);
    if (tab.floating.delete(pane.id) && !inTree(tab, pane.id)) {
      tab.panes.delete(pane.id);
      pane.dispose();
      tab.active = this.tiledAnchor(tab);
      tab.last = null;
      this.renderLayout(tab);
      tab.panes.get(tab.active)?.focus();
      return;
    }
    const fallback = cycle(tab.root, pane.id, -1);
    const next = tab.last != null && tab.last !== pane.id && tab.panes.has(tab.last) ? tab.last : fallback;
    tab.root = removePane(tab.root, pane.id) ?? leaf(next);
    tab.panes.delete(pane.id);
    pane.dispose();
    tab.active = next;
    tab.last = null;
    if (tab.zoomed === pane.id) tab.zoomed = null;
    this.renderLayout(tab);
    tab.panes.get(next)?.focus();
  }

  private focusCycle(step: 1 | -1): void {
    const tab = this.cur();
    if (!tab) return;
    this.focusPane(tab, cycle(tab.root, tab.active, step));
  }

  /** Donne le focus à un panneau de l'onglet (et quitte le zoom s'il en cache un autre). */
  private focusPane(tab: Tab, id: number): void {
    if (!tab.panes.has(id)) return;
    // Onglet caché d'un groupe : on l'affiche.
    if (!tab.floating.has(id) && !paneOrder(tab.root).includes(id) && inTree(tab, id)) {
      tab.root = showInStack(tab.root, id);
      tab.last = tab.active;
      tab.active = id;
      this.renderLayout(tab);
      tab.panes.get(id)?.focus();
      return;
    }
    if (id !== tab.active) {
      tab.last = tab.active;
      tab.active = id;
    }
    if (tab.zoomed != null && tab.zoomed !== id) {
      tab.zoomed = null;
      this.renderLayout(tab);
    } else {
      this.markActivePane(tab);
      this.renderTabs();
      this.renderStatus();
    }
    tab.panes.get(id)?.focus();
  }

  private focusDirection(dir: Direction): void {
    const tab = this.cur();
    if (!tab || tab.panes.size < 2) return;
    if (tab.zoomed != null) {
      // En zoom, les autres panneaux sont cachés : on les remet pour mesurer.
      tab.zoomed = null;
      this.renderLayout(tab);
    }
    const rects = new Map<number, Rect>();
    for (const [id, p] of tab.panes) {
      const r = p.el.getBoundingClientRect();
      rects.set(id, { x: r.left, y: r.top, w: r.width, h: r.height });
    }
    const target = neighbor(rects, tab.active, dir);
    if (target != null) this.focusPane(tab, target);
  }

  private focusNumber(n: number): void {
    const tab = this.cur();
    if (!tab) return;
    const id = paneOrder(tab.root)[n - 1];
    if (id != null) this.focusPane(tab, id);
  }

  private closeOthers(): void {
    const tab = this.cur();
    if (!tab || tab.panes.size < 2) return;
    this.searchBar.close();
    for (const [id, p] of tab.panes) {
      if (id === tab.active) continue;
      p.dispose();
      tab.panes.delete(id);
    }
    tab.root = leaf(tab.active);
    tab.floating.clear();
    tab.restore.clear();
    tab.free = false;
    tab.last = null;
    tab.zoomed = null;
    this.renderLayout(tab);
    tab.panes.get(tab.active)?.focus();
  }

  /** Liste filtrable de tous les panneaux de tous les onglets. */
  private showSwitcher(): void {
    const items: PaletteItem[] = [];
    this.tabs.forEach((tab, ti) => {
      [...new Set([...allPanes(tab.root), ...tab.floating.keys()])].forEach((id, pi) => {
        const p = tab.panes.get(id);
        if (!p) return;
        const here = ti === this.activeTab && id === tab.active;
        items.push({
          group: `Onglet ${ti + 1}`,
          label: `${pi + 1}  ${p.displayTitle}${p.cwd ? `  —  ${p.cwd}` : ""}`,
          hint: here ? "actif" : undefined,
          run: () => {
            if (ti !== this.activeTab) this.selectTab(ti);
            this.focusPane(tab, id);
          },
        });
      });
    });
    this.palette.show(items, "Aller à la fenêtre… (nom, dossier, numéro)");
  }

  /** Échange la fenêtre active avec la suivante (ou la précédente) : place et position. */
  private swapNext(step: 1 | -1): void {
    const tab = this.cur();
    if (!tab || tab.panes.size < 2 || !inTree(tab, tab.active)) return;
    const other = cycle(tab.root, tab.active, step);
    if (other === tab.active) return;
    tab.root = swapPanes(tab.root, tab.active, other);
    const a = tab.floating.get(tab.active);
    const b = tab.floating.get(other);
    if (tab.free && a && b) {
      tab.floating.set(tab.active, b);
      tab.floating.set(other, a);
    }
    this.renderLayout(tab);
    tab.panes.get(tab.active)?.focus();
  }

  private markActivePane(tab: Tab): void {
    const order = [...new Set([...paneOrder(tab.root), ...tab.floating.keys()])];
    this.updateHeaders(tab);
    for (const p of tab.panes.values()) {
      p.el.classList.toggle("active", p.id === tab.active);
      const n = order.indexOf(p.id) + 1;
      p.badge.textContent = n > 0 && n <= 9 ? String(n) : "";
    }
  }

  private renderLayout(tab: Tab): void {
    const shown = arranged(tab.root, tab.arrangement, tab.masterRatio);
    const build = (node: LayoutNode): HTMLElement => {
      if (node.type === "leaf" && node.stack) return this.buildStack(tab, node.pane, node.stack);
      if (node.type === "leaf") return tab.panes.get(node.pane)!.el;
      const a = h("div", { class: "split-child" }, build(node.a));
      const b = h("div", { class: "split-child" }, build(node.b));
      const setFlex = () => {
        a.style.flex = `${node.ratio} 1 0`;
        b.style.flex = `${1 - node.ratio} 1 0`;
      };
      setFlex();
      const divider = h("div", { class: `divider ${node.dir}`, role: "separator", "aria-orientation": node.dir === "row" ? "vertical" : "horizontal" });
      const container = h("div", { class: `split ${node.dir}` }, a, divider, b);
      divider.onmousedown = (e) => {
        e.preventDefault();
        const rect = container.getBoundingClientRect();
        document.body.classList.add(node.dir === "row" ? "resizing-col" : "resizing-row");
        const move = (ev: MouseEvent) => {
          node.ratio = clampRatio(node.dir === "row" ? (ev.clientX - rect.left) / rect.width : (ev.clientY - rect.top) / rect.height);
          setFlex();
        };
        const up = () => {
          document.removeEventListener("mousemove", move);
          document.removeEventListener("mouseup", up);
          document.body.classList.remove("resizing-col", "resizing-row");
          // Disposition « master » : la part de la grande fenêtre est retenue.
          if (node === shown && tab.arrangement === "master") tab.masterRatio = node.ratio;
          this.scheduleSave();
        };
        document.addEventListener("mousemove", move);
        document.addEventListener("mouseup", up);
      };
      divider.ondblclick = () => {
        node.ratio = node === shown && tab.arrangement === "master" ? this.config().appearance.tiling.master_ratio : 0.5;
        if (node === shown && tab.arrangement === "master") tab.masterRatio = node.ratio;
        setFlex();
      };
      return container;
    };
    if (tab.zoomed != null && (tab.free || !tab.panes.has(tab.zoomed))) tab.zoomed = null;
    // Les fenêtres du groupe ne gardent pas de position ; les indépendantes flottent par-dessus.
    for (const [id, p] of tab.panes) {
      const r = tab.floating.get(id);
      p.el.classList.toggle("floating", !!r);
      if (r) this.placeFloating(p, r);
      else Object.assign(p.el.style, { left: "", top: "", width: "", height: "", zIndex: "" });
    }
    const floats = [...tab.floating.keys()].map((id) => tab.panes.get(id)!.el);
    if (tab.free) tab.view.replaceChildren(...floats);
    else if (tab.zoomed != null) tab.view.replaceChildren(tab.panes.get(tab.zoomed)!.el);
    else tab.view.replaceChildren(build(shown), ...floats);
    tab.view.classList.toggle("free", tab.free);
    tab.view.classList.toggle("broadcast", tab.broadcast);
    tab.view.dataset.arrangement = tab.arrangement;
    tab.view.classList.toggle("single", tab.panes.size === 1 && !tab.free);
    tab.view.classList.toggle("zoomed", tab.zoomed != null);
    this.markActivePane(tab);
    for (const p of tab.panes.values()) p.queueFit();
    this.renderTabs();
    this.renderStatus();
    this.scheduleSave();
  }

  /** Case contenant un groupe à onglets : une rangée d'onglets, puis la fenêtre affichée. */
  private buildStack(tab: Tab, shown: number, members: number[]): HTMLElement {
    const bar = h("div", { class: "stack-tabs", role: "tablist" });
    members.forEach((id, i) => {
      const p = tab.panes.get(id);
      if (!p) return;
      const btn = h(
        "button",
        { class: `stack-tab${id === shown ? " on" : ""}${p.exited ? " exited" : ""}`, role: "tab", type: "button", "data-pane": String(id), title: "clic du milieu : fermer" },
        h("span", { class: "st-title" }, this.stackLabel(p, i)),
      );
      btn.addEventListener("mousedown", (e) => {
        e.preventDefault();
        if (e.button === 1) void this.closePane(p, false);
      });
      btn.addEventListener("click", () => this.focusPane(tab, id));
      bar.append(btn);
    });
    return h("div", { class: "stack" }, bar, tab.panes.get(shown)!.el);
  }

  // ------------------------------------------------------- groupes, espaces

  /** Alt+G : groupe la fenêtre avec la suivante (onglets), ou défait son groupe. */
  private toggleGroup(): void {
    const tab = this.cur();
    if (!tab || tab.free || !inTree(tab, tab.active)) {
      toast("Les groupes à onglets concernent les fenêtres rangées (pas détachées).", "info", 2200);
      return;
    }
    if (leafOf(tab.root, tab.active)?.stack) {
      tab.root = ungroup(tab.root, tab.active);
    } else {
      const order = paneOrder(tab.root);
      if (order.length < 2) {
        toast("Ouvrez une autre fenêtre (Alt+D) pour faire un groupe à onglets.", "info", 2200);
        return;
      }
      const other = cycle(tab.root, tab.active, 1);
      tab.root = showInStack(groupInto(tab.root, tab.active, other), tab.active);
    }
    tab.zoomed = null;
    this.renderLayout(tab);
    tab.panes.get(tab.active)?.focus();
  }

  /** Alt+W / Alt+Maj+W : onglet suivant / précédent du groupe. */
  private stepGroup(step: 1 | -1): void {
    const tab = this.cur();
    const stack = tab ? leafOf(tab.root, tab.active)?.stack : null;
    if (!tab || !stack) return;
    const i = stack.indexOf(tab.active);
    this.focusPane(tab, stack[(i + step + stack.length) % stack.length]);
  }

  private static ARRANGEMENTS: Arrangement[] = ["dwindle", "master", "columns"];
  private static ARRANGEMENT_LABELS: Record<Arrangement, string> = { dwindle: "dwindle (arbre)", master: "master (grande + pile)", columns: "colonnes" };

  /** Alt+A : disposition suivante pour cet espace. */
  private cycleArrangement(): void {
    const tab = this.cur();
    if (!tab) return;
    const list = App.ARRANGEMENTS;
    tab.arrangement = list[(list.indexOf(tab.arrangement) + 1) % list.length];
    if (tab.free) this.toggleFree();
    this.renderLayout(tab);
    tab.panes.get(tab.active)?.focus();
    this.flashLabel(`disposition : ${App.ARRANGEMENT_LABELS[tab.arrangement]}`);
  }

  /** Étiquette brève au centre (comme le numéro d'espace). */
  private flashLabel(text: string): void {
    document.querySelector(".ws-flash")?.remove();
    const el = h("div", { class: "ws-flash label", role: "status" }, text);
    document.body.append(el);
    window.setTimeout(() => el.remove(), 900);
  }

  private toggleBroadcast(): void {
    const tab = this.cur();
    if (!tab) return;
    tab.broadcast = !tab.broadcast;
    this.renderLayout(tab);
    tab.panes.get(tab.active)?.focus();
    toast(
      tab.broadcast ? `Envoi à toutes les fenêtres de l'espace (${tab.panes.size}) : ce que vous tapez part partout. Alt+Maj+B pour arrêter.` : "Envoi à toutes les fenêtres arrêté.",
      tab.broadcast ? "error" : "info",
      tab.broadcast ? 4000 : 1800,
    );
  }

  // ------------------------------------------------------ fenêtre spéciale

  /** Alt+² : un terminal flottant par-dessus tout, qui se cache aussitôt. */
  private async toggleScratch(): Promise<void> {
    if (this.scratchShown) {
      this.hideScratch();
      return;
    }
    let created = false;
    if (!this.scratch) {
      const pane = new TerminalPane(this, null, this.activePane()?.cwd ?? null);
      this.scratch = this.makeTab(leaf(pane.id), [pane], pane.id);
      this.scratch.view.classList.add("active");
      this.scratchBox.replaceChildren(this.scratch.view);
      created = true;
    }
    this.scratchShown = true;
    this.scratchBox.classList.add("show");
    this.scratchBox.removeAttribute("aria-hidden");
    this.renderLayout(this.scratch);
    if (created) await this.scratch.panes.get(this.scratch.active)!.start();
    this.scratch?.panes.get(this.scratch.active)?.focus();
  }

  private hideScratch(refocus = true): void {
    if (!this.scratchShown) return;
    this.scratchShown = false;
    this.scratchBox.classList.remove("show");
    this.scratchBox.setAttribute("aria-hidden", "true");
    this.searchBar.close();
    this.renderTabs();
    this.renderStatus();
    if (refocus) {
      const t = this.tabs[this.activeTab];
      t?.panes.get(t.active)?.focus();
    }
  }

  // ------------------------------------------------- dispositions nommées

  private showLayouts(): void {
    const list = this.config().layouts;
    if (!list.length) {
      toast("Aucune disposition : ajoutez-en dans layouts.toml (Ctrl+, ouvre le dossier).", "info", 3500);
      return;
    }
    this.palette.show(
      list.map((l) => ({
        group: "Disposition",
        label: l.name || l.id,
        hint: `${App.layoutSize(l)} fenêtre${App.layoutSize(l) > 1 ? "s" : ""}${l.workspace.length > 1 ? ` · ${l.workspace.length} espaces` : ""}${l.id === this.config().main.startup.layout ? " · au démarrage" : ""}`,
        run: () => void this.openLayout(l),
      })),
      "Ouvrir une disposition…",
    );
  }

  /** Nombre de fenêtres d'une disposition (tous espaces confondus). */
  private static layoutSize(def: LayoutDef): number {
    const one = (w: WorkspaceDef) => (w.tree ? countCells(w.tree) : Math.max(1, w.pane.length));
    return def.workspace.length ? def.workspace.reduce((n, w) => n + one(w), 0) : one(def);
  }

  /**
   * Ouvre une disposition nommée : un espace par [[layout.workspace]] (ou un
   * seul), ses fenêtres selon la grille ou la liste, puis tape les commandes
   * dès que chaque shell est prêt. `replace` : remplace tous les espaces
   * ouverts (lancement d'Aether).
   */
  async openLayout(def: LayoutDef, replace = false): Promise<void> {
    this.hideScratch(false);
    if (replace) {
      for (const t of this.tabs) {
        for (const p of t.panes.values()) p.dispose();
        t.view.remove();
      }
      this.tabs = [];
      this.activeTab = -1;
    }
    const spaces = def.workspace.length ? def.workspace : [def];
    const first = this.tabs.length;
    const starts: Promise<void>[] = [];
    for (const ws of spaces) {
      const built = this.buildWorkspace(ws, def.cwd);
      this.tabs.push(built.tab);
      this.workspace.append(built.tab.view);
      starts.push(...built.panes.map(async ({ pane, command }, i) => {
        // Démarrages légèrement décalés : lancer plusieurs PowerShell exactement
        // en même temps ralentit beaucoup chacun d'eux sous Windows.
        if (i > 0) await new Promise((r) => window.setTimeout(r, 120 * i));
        // PowerShell intégré lance la commande lui-même ; sinon on la tape au premier prompt.
        const ran = await pane.start(command);
        if (command && !ran) {
          if (await pane.whenReady()) pane.send(`${command}\r`);
          else pane.note(`Aether : « ${command} » n'a pas été lancé, le shell n'était pas prêt. Tapez-le quand le prompt apparaît.`);
        }
      }));
    }
    this.selectTab(first);
    for (const t of this.tabs.slice(first)) this.renderLayout(t);
    this.flashLabel(def.name || def.id);
    await Promise.all(starts);
    this.activePane()?.focus();
  }

  /** Un espace d'une disposition : fenêtres et arbre de divisions. */
  private buildWorkspace(ws: WorkspaceDef, cwd: string | null): { tab: Tab; panes: { pane: TerminalPane; command: string | null }[] } {
    const made: { pane: TerminalPane; command: string | null }[] = [];
    const make = (c: CellDef | undefined) => {
      const pane = new TerminalPane(this, c?.profile ?? null, c?.cwd ?? ws.cwd ?? cwd);
      made.push({ pane, command: c?.command ?? null });
      return pane.id;
    };
    let root: LayoutNode;
    if (ws.tree) {
      const build = (n: GridNode): LayoutNode =>
        n.type === "cell" ? leaf(make(ws.cells[n.name])) : { type: "split", dir: n.dir, ratio: clampRatio(n.ratio), a: build(n.a), b: build(n.b) };
      root = build(ws.tree);
    } else {
      const specs = ws.pane.length ? ws.pane : [{ profile: null, cwd: null, command: null }];
      const ids = specs.map((sp) => make(sp));
      root = leaf(ids[0]);
      for (let i = 1; i < ids.length; i++) root = splitPane(root, ids[i - 1], ids[i], i % 2 ? "row" : "column");
    }
    const tab = this.makeTab(root, made.map((m) => m.pane), made[0].pane.id);
    // Une grille est une disposition exacte : pas de réarrangement automatique.
    if (ws.tree) tab.arrangement = "dwindle";
    else if (ws.arrangement) tab.arrangement = ws.arrangement;
    return { tab, panes: made };
  }

  /** « Enregistrer les espaces comme disposition… » : nom, commandes, démarrage. */
  async saveLayoutDialog(): Promise<void> {
    const tabs = this.tabs.filter((t) => t.panes.size > 0);
    if (!tabs.length) return;
    const profiles = this.state.snapshot;
    // Une ligne par fenêtre rangée : sa commande (la dernière lancée) est modifiable.
    const rows: { tab: number; pane: TerminalPane; name: string; input: HTMLInputElement }[] = [];
    tabs.forEach((t, ti) => {
      paneOrder(t.root).forEach((id, pi) => {
        const pane = t.panes.get(id)!;
        const input = h("input", { type: "text", class: "sv-cmd", placeholder: "(shell seul)", value: pane.blocks.lastCommand ?? "" });
        rows.push({ tab: ti, pane, name: `p${pi + 1}`, input });
      });
    });
    const nameInput = h("input", { type: "text", class: "sv-name", placeholder: "Mon bureau", value: "" });
    const startup = h("input", { type: "checkbox" });
    startup.checked = true;
    const list = h(
      "div",
      { class: "sv-list" },
      ...tabs.map((t, ti) =>
        h(
          "div",
          { class: "sv-space" },
          h("strong", {}, tabs.length > 1 ? `Espace ${this.tabs.indexOf(t) + 1}` : "Fenêtres"),
          ...rows
            .filter((r) => r.tab === ti)
            .map((r) => h("label", { class: "sv-row" }, h("span", { class: "sv-where" }, `${r.name.slice(1)} · ${this.headTitle(r.pane)}`), r.input)),
        ),
      ),
    );
    const body = h(
      "div",
      { class: "sv-body" },
      h("label", { class: "sv-row" }, h("span", { class: "sv-where" }, "Nom"), nameInput),
      h("p", { class: "sv-help" }, "Chaque fenêtre rouvrira à sa place et à sa taille, dans son dossier, avec la commande ci-dessous (la dernière lancée ; videz pour un simple shell)."),
      list,
      h("label", { class: "sv-check" }, startup, " Ouvrir cette disposition au lancement d'Aether"),
    );
    const ok = await formDialog("Enregistrer les espaces comme disposition", body, "Enregistrer", () => nameInput.focus());
    if (!ok) return;
    const name = nameInput.value.trim() || "Mon bureau";
    const id = slug(name) || "bureau";
    const workspaces: ipc.SavedWorkspace[] = tabs.map((t, ti) => {
      const own = rows.filter((r) => r.tab === ti);
      const names = new Map(own.map((r) => [r.pane.id, r.name]));
      const g = toGrid(t.root, (p) => names.get(p) ?? `p${p}`);
      const cells: ipc.SavedWorkspace["cells"] = {};
      for (const r of own) {
        const prof = r.pane.profile?.id && r.pane.profile.id !== profiles.default_profile ? r.pane.profile.id : null;
        cells[r.name] = { command: r.input.value.trim() || null, cwd: r.pane.cwd, profile: prof };
      }
      return { name: "", ...g, cells };
    });
    try {
      await ipc.saveLayout(id, name, workspaces, startup.checked);
      toast(startup.checked ? `Disposition « ${name} » enregistrée : elle s'ouvrira au prochain lancement.` : `Disposition « ${name} » enregistrée (Alt+L pour l'ouvrir).`, "success", 4000);
    } catch (e) {
      toast(String(e), "error", 6000);
    }
  }

  // ------------------------------------------------------------- session

  private scheduleSave(): void {
    if (!this.sessionReady) return;
    clearTimeout(this.saveTimer);
    this.saveTimer = window.setTimeout(() => void this.saveSession(), 1000);
  }

  private snapshotSession(): SavedSession {
    return {
      version: 1,
      active: this.activeTab,
      tabs: this.tabs.map((t) => ({
        root: t.root,
        panes: Object.fromEntries([...t.panes].map(([id, p]) => [String(id), { profile: p.profile?.id ?? null, cwd: p.cwd }])),
        active: t.active,
        floating: [...t.floating],
        free: t.free,
        arrangement: t.arrangement,
        masterRatio: t.masterRatio,
      })),
    };
  }

  async saveSession(): Promise<void> {
    if (!this.sessionReady || !this.config().main.session.restore) return;
    clearTimeout(this.saveTimer);
    try {
      await ipc.saveSession(JSON.stringify(this.snapshotSession()));
    } catch (e) {
      console.warn("session non enregistrée", e);
    }
  }

  /** Rouvre les espaces de la dernière fois. Faux si rien à restaurer. */
  private async restoreSession(): Promise<boolean> {
    let saved: SavedSession;
    try {
      const raw = await ipc.loadSession();
      if (!raw) return false;
      saved = JSON.parse(raw);
    } catch {
      return false;
    }
    if (saved?.version !== 1 || !Array.isArray(saved.tabs) || !saved.tabs.length) return false;
    const starts: Promise<void>[] = [];
    const profiles = new Set(this.state.snapshot.profiles.map((p) => p.id));
    for (const st of saved.tabs.slice(0, 20)) {
      const root = sanitize(st.root);
      if (!root || typeof st.panes !== "object") continue;
      const ids = new Map<number, TerminalPane>();
      const make = (old: number) => {
        const known = ids.get(old);
        if (known) return known.id;
        const sp = st.panes[String(old)] ?? { profile: null, cwd: null };
        const pane = new TerminalPane(this, sp.profile && profiles.has(sp.profile) ? sp.profile : null, typeof sp.cwd === "string" ? sp.cwd : null);
        ids.set(old, pane);
        return pane.id;
      };
      const tree = mapIds(root, make);
      const floating = new Map<number, Rect>();
      for (const [old, r] of Array.isArray(st.floating) ? st.floating : []) {
        if (!r || typeof r.x !== "number") continue;
        const id = ids.get(old)?.id ?? make(old);
        floating.set(id, { x: r.x, y: r.y, w: Math.max(260, r.w), h: Math.max(150, r.h) });
      }
      const panes = [...ids.values()];
      if (!panes.length) continue;
      const active = ids.get(st.active)?.id ?? panes[0].id;
      const tab = this.makeTab(tree, panes, paneOrder(tree).includes(active) || floating.has(active) ? active : paneOrder(tree)[0]);
      tab.floating = floating;
      tab.free = !!st.free && floating.size > 0;
      if (App.ARRANGEMENTS.includes(st.arrangement)) tab.arrangement = st.arrangement;
      if (typeof st.masterRatio === "number") tab.masterRatio = clampRatio(st.masterRatio);
      this.tabs.push(tab);
      this.workspace.append(tab.view);
      for (const p of panes) starts.push(p.start().then(() => undefined));
    }
    if (!this.tabs.length) return false;
    this.activeTab = -1;
    this.selectTab(Math.min(Math.max(0, saved.active | 0), this.tabs.length - 1));
    for (const t of this.tabs) this.renderLayout(t);
    await Promise.all(starts);
    this.activePane()?.focus();
    if (this.tabs.length > 1 || this.tabs[0].panes.size > 1) toast(`Session restaurée : ${this.tabs.length} espace${this.tabs.length > 1 ? "s" : ""}.`, "info", 2200);
    return true;
  }

  // ------------------------------------------------------------- interface

  private wireChrome(): void {
    const btn = (id: string, fn: (el: HTMLElement) => void) => {
      const el = document.getElementById(id)!;
      el.addEventListener("click", () => fn(el));
    };
    btn("btn-new-tab", () => void this.newTab(null));
    btn("btn-profiles", (el) => this.profileMenu(el));
    btn("btn-palette", () => this.run("palette.toggle"));
    btn("btn-min", () => void this.win.minimize());
    btn("btn-max", () => void this.win.toggleMaximize());
    btn("btn-close", () => void this.win.close());
    btn("wm-min", () => void this.win.minimize());
    btn("wm-max", () => void this.toggleMaximize());
    btn("wm-close", () => void this.win.close());
    // Révélée quand la souris touche le haut de la fenêtre (plus fiable que :hover seul).
    document.addEventListener("mousemove", (e) => {
      if (this.miniBar.hidden || document.body.classList.contains("dragging-window")) return;
      const show = this.miniBar.classList.contains("show") ? e.clientY < 34 : e.clientY < 6;
      this.miniBar.classList.toggle("show", show);
    });
    document.documentElement.addEventListener("mouseleave", () => this.miniBar.classList.remove("show"));
    // Fenêtre sans cadre : ses bords se tirent pour la redimensionner.
    for (const edge of document.querySelectorAll<HTMLElement>("#resize-edges [data-edge]")) {
      edge.addEventListener("mousedown", (e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        void this.win.startResizeDragging(edge.dataset.edge as Parameters<typeof this.win.startResizeDragging>[0]);
      });
    }
    const syncMax = async () => {
      const max = await this.win.isMaximized();
      const full = await this.win.isFullscreen();
      document.body.classList.toggle("maximized", max);
      document.body.classList.toggle("fullscreen", full);
      if (this.screenFilling !== (max || full)) {
        this.screenFilling = max || full;
        this.applyTopbar();
      }
    };
    void syncMax();
    void this.win.onResized(() => void syncMax());
    this.miniBar.addEventListener("dblclick", (e) => {
      if (!(e.target as HTMLElement).closest("button")) void this.toggleMaximize();
    });
    // Les boutons ne prennent pas le focus au clic : le terminal le garde.
    for (const bar of [this.topbar, this.statusbar, this.miniBar]) {
      bar.addEventListener("mousedown", (e) => {
        if ((e.target as HTMLElement).closest("button")) e.preventDefault();
      });
    }
    document.getElementById("drag-zone")!.addEventListener("dblclick", () => void this.toggleMaximize());
  }

  /**
   * Barre du haut. En petit, la fenêtre se comporte comme une fenêtre normale :
   * elle a toujours sa barre de titre (la tenir pour déplacer, double-clic pour
   * agrandir, glisser contre un bord de l'écran pour l'ancrer), quel que soit le
   * mode. Agrandie en bureau en tuiles, la barre disparaît et la bande du haut
   * garde réduire / agrandir / fermer à portée.
   */
  private applyTopbar(): void {
    const cfg = this.config();
    const wanted = isTiling(cfg) ? false : cfg.main.topbar.enabled;
    this.topbar.hidden = !wanted && this.screenFilling;
    document.body.classList.toggle("no-topbar", this.topbar.hidden);
    this.miniBar.hidden = !this.topbar.hidden;
    if (this.miniBar.hidden) this.miniBar.classList.remove("show");
  }

  /** Agrandir, ou remettre la fenêtre en petit (même en bureau en tuiles). */
  private async toggleMaximize(): Promise<void> {
    if (await this.win.isFullscreen()) await this.win.setFullscreen(false);
    if (await this.win.isMaximized()) {
      await this.win.unmaximize();
      toast("Fenêtre en petit : tenez le haut pour la déplacer, tirez un bord pour la redimensionner. Alt+M pour l'agrandir.", "info", 3200);
    } else await this.win.maximize();
  }

  private profileMenu(anchor: HTMLElement): void {
    const items: { label: string; hint: string; run: () => void }[] = this.state.snapshot.profiles.map((p) => ({
      label: p.name,
      hint: p.id === this.state.snapshot.default_profile ? "par défaut" : p.detected ? "" : "perso",
      run: () => void this.newTab(p.id),
    }));
    const chord = this.keys.chordFor("config.open");
    items.push({ label: "Ouvrir la configuration…", hint: chord ? prettyChord(chord) : "", run: () => this.run("config.open") });
    popupMenu(anchor, items);
  }

  private renderTabs(): void {
    const items = this.tabs.map((tab, i) => {
      const pane = tab.panes.get(tab.active);
      const exited = pane?.exited;
      const title = pane?.displayTitle ?? "Terminal";
      const close = h("button", { class: "tab-close", title: "Fermer l'onglet", "aria-label": "Fermer l'onglet" }, "✕");
      const el = h(
        "div",
        { class: `tab${i === this.activeTab ? " active" : ""}${exited ? " exited" : ""}`, role: "tab", title },
        h("span", { class: "tab-dot" }),
        h("span", { class: "tab-num" }, String(i + 1)),
        h("span", { class: "tab-title" }, title.length > 32 ? `…${title.slice(-31)}` : title),
        tab.panes.size > 1 ? h("span", { class: "tab-count" }, String(tab.panes.size)) : null,
        close,
      );
      el.onmousedown = (e) => {
        if (e.button === 1) {
          e.preventDefault();
          void this.closeTab(i);
        }
      };
      el.onclick = (e) => {
        if (e.target === close) void this.closeTab(i);
        else this.selectTab(i);
      };
      return el;
    });
    this.tabStrip.replaceChildren(...items);
    const label = document.getElementById("active-profile")!;
    label.hidden = !this.config().main.topbar.show_profile;
    label.textContent = this.activePane()?.profile?.name ?? "";
  }

  renderStatus(): void {
    const cfg = this.config();
    const p = this.activePane();
    const seg = (cls: string, text: string, title = "", onClick?: () => void) => {
      const el = h(onClick ? "button" : "span", { class: `seg ${cls}`, title }, text);
      if (onClick) el.addEventListener("click", onClick);
      return el;
    };
    const left: HTMLElement[] = [];
    for (const item of cfg.main.statusbar.items) {
      if (!p) break;
      if (item === "profile") left.push(seg("accent", p.profile?.name ?? "—", p.profile?.command ?? ""));
      else if (item === "cwd")
        left.push(p.cwd ? seg("", p.cwd, "Répertoire courant") : seg("muted", "dossier : —", "Le shell n'envoie pas son dossier courant. Voir docs/shell-integration.md"));
      else if (item === "exit") {
        const code = p.exited ? p.exitCode : p.lastExit;
        if (code != null) left.push(seg(code === 0 ? "ok" : "bad", code === 0 ? "✓ 0" : `✗ ${code}`, "Code de sortie de la dernière commande"));
      } else if (item === "size") left.push(seg("muted", `${p.term.cols}×${p.term.rows}`, `Taille (rendu ${p.renderer.toUpperCase()})`));
      else if (item === "pid" && p.pid != null) left.push(seg("muted", `pid ${p.pid}`));
    }
    const right: HTMLElement[] = [];
    if (this.errors.length) {
      right.push(seg("bad", `⚠ ${this.errors.length} erreur${this.errors.length > 1 ? "s" : ""} de config`, "Afficher", () => this.showErrors()));
    }
    right.push(seg("muted link", `◐ Apparence · ${Math.round(effectiveOpacity(cfg, this.theme) * 100)} %`, "Apparence (Ctrl+Shift+A) — opacité : Ctrl+Alt+↑/↓", () => this.run("appearance.menu")));
    right.push(seg("muted link", this.theme.name, "Studio de thème", () => this.run("studio.open")));
    const paletteKey = this.keys.chordFor("palette.toggle");
    if (paletteKey) right.push(seg("muted link", prettyChord(paletteKey), "Palette de commandes", () => this.run("palette.toggle")));
    this.statusbar.replaceChildren(h("div", { class: "status-left" }, ...left), h("div", { class: "status-right" }, ...right));
  }

  private showPalette(mode: "all" | "profile" | "theme" = "all"): void {
    const items: PaletteItem[] = [];
    const titles = new Map(this.state.actions.map((a) => [a.id, a.title]));
    if (mode === "all") {
      for (const id of Object.keys(this.handlers) as ActionId[]) {
        if (id === "palette.toggle") continue;
        const chord = this.keys.chordFor(id);
        items.push({ group: "Commande", label: titles.get(id) ?? id, hint: chord ? prettyChord(chord) : undefined, run: () => this.run(id) });
      }
    }
    if (mode === "all") {
      for (const l of this.config().layouts) {
        items.push({ group: "Disposition", label: `Disposition : ${l.name || l.id}`, run: () => void this.openLayout(l) });
      }
    }
    if (mode === "all" || mode === "profile") {
      for (const p of this.state.snapshot.profiles) {
        items.push({ group: "Profil", label: `Nouvel onglet : ${p.name}`, run: () => void this.newTab(p.id) });
        if (mode === "all") {
          items.push({ group: "Profil", label: `Diviser à droite : ${p.name}`, run: () => void this.split("row", p.id) });
          items.push({ group: "Profil", label: `Diviser en dessous : ${p.name}`, run: () => void this.split("column", p.id) });
        }
      }
    }
    if (mode === "all" || mode === "theme") {
      for (const t of Object.values(this.config().themes)) {
        const current = t.id === this.config().appearance.theme;
        items.push({
          group: "Thème",
          label: `${t.name}${t.builtin ? "" : " (perso)"}`,
          hint: current ? "actuel" : t.variant === "light" ? "clair" : undefined,
          run: () =>
            ipc
              .setTheme(t.id)
              .then((backup) => backup && toast("appearance.toml mis à jour (sauvegarde dans backups/)", "info", 2500))
              .catch((e) => toast(String(e), "error")),
        });
      }
    }
    const placeholder = mode === "profile" ? "Choisir un profil…" : mode === "theme" ? "Choisir un thème…" : undefined;
    this.palette.show(items, placeholder);
  }

  currentTheme(): Theme {
    return this.theme;
  }

  profiles(): Profile[] {
    return this.state.snapshot.profiles;
  }

  /** Panneau Apparence › Règles : les fenêtres ouvertes, pour voir ce qui correspond. */
  paneFacts(): { label: string; facts: PaneFacts }[] {
    const out: { label: string; facts: PaneFacts }[] = [];
    this.tabs.forEach((tab, i) => {
      for (const p of tab.panes.values()) {
        const f = p.facts();
        const what = f.ssh ? `ssh ${f.ssh}` : f.command ?? p.displayTitle;
        out.push({ label: `Espace ${i + 1} · ${what}${f.cwd ? ` — ${f.cwd}` : ""}`, facts: f });
      }
    });
    return out;
  }

  /** Éditeur de dispositions › Essayer : ferme le panneau et ouvre la disposition. */
  tryLayout(def: LayoutDef): void {
    this.look.close();
    void this.openLayout(def);
  }

  setStartupLayout(id: string): Promise<void> {
    return ipc.setAppearance([["startup.layout", id]]);
  }

  confirm(title: string, body: string, label: string): Promise<boolean> {
    return confirmDialog(title, body, label);
  }

  monitors(): Promise<MonitorInfo[]> {
    return ipc.listMonitors().catch(() => []);
  }

  applyWindowNow(): Promise<void> {
    return ipc.applyWindowNow().catch((e) => toast(String(e), "info", 4000));
  }

  arrangement(): Arrangement {
    return this.cur()?.arrangement ?? this.config().appearance.tiling.layout;
  }

  /** Panneau Apparence : disposition de l'espace affiché, retenue comme défaut. */
  setArrangement(a: Arrangement): void {
    const tab = this.cur();
    if (tab) {
      tab.arrangement = a;
      if (tab.free) this.toggleFree();
      this.renderLayout(tab);
    }
    void this.setLooks([["tiling.layout", a]]);
  }

  setLooks(entries: [string, ipc.LookValue][], label?: string): Promise<void> {
    return ipc
      .setAppearance(entries)
      .then(() => {
        if (label) toast(label, "info", 1400);
      })
      .catch((e) => toast(String(e), "error"));
  }

  /** Effet de fond effectif (le bureau en tuiles n'utilise jamais Mica). */
  private effectiveEffect(): string {
    return effectiveEffect(this.config(), this.theme);
  }

  /**
   * Règle l'opacité. Mica est un fond opaque de Windows : avec lui, aucune
   * transparence ne se voit. On passe donc à « aucun effet » en le disant.
   */
  async setOpacity(value: number, label?: string): Promise<void> {
    const entries: [string, ipc.LookValue][] = [["window.opacity", value]];
    if (value < 1 && this.effectiveEffect() === "mica") {
      entries.unshift(["window.effect", "none"]);
      toast("Mica est un fond opaque : effet passé à « aucun » pour que le fond d'écran se voie. Ctrl+Shift+A › Effet acrylique pour un fond flouté.", "info", 6000);
    }
    await this.setLooks(entries, label);
  }

  private stepOpacity(delta: number): void {
    const now = effectiveOpacity(this.config(), this.theme);
    const next = Math.round(Math.min(1, Math.max(0.05, now + delta)) * 100) / 100;
    if (next === now) return;
    // Appliqué tout de suite ; la configuration rechargée confirmera.
    this.config().appearance.window.opacity = next;
    this.applyState();
    void this.setOpacity(next, `Opacité des fenêtres : ${Math.round(next * 100)} %`);
  }

  private showErrors(): void {
    if (!this.errors.length) {
      toast("Aucune erreur de configuration", "success", 1800);
      return;
    }
    const list = h("ul", { class: "error-list" }, ...this.errors.map((e) => h("li", {}, h("strong", {}, e.file), h("pre", {}, e.message))));
    const intro = h("p", {}, `Corrigez ces fichiers dans ${this.state.config_dir} : la configuration est rechargée automatiquement à l'enregistrement. En attendant, la dernière configuration valide reste appliquée.`);
    infoDialog("Erreurs de configuration", h("div", {}, intro, list), [{ label: "Ouvrir le dossier", run: () => this.run("config.open") }]);
  }
}
