// Espace de travail : onglets, panneaux divisés, barres, raccourcis.

import { getCurrentWindow } from "@tauri-apps/api/window";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import type { ActionId } from "./actions";
import * as ipc from "./ipc";
import { KeyMap, prettyChord } from "./keys";
import {
  clampRatio,
  cascade,
  cycle,
  leaf,
  moveItem,
  movePane,
  neighbor,
  panes as paneOrder,
  removePane,
  splitPane,
  swapPanes,
  type Dir,
  type Direction,
  type LayoutNode,
  type Rect,
} from "./layout";
import { LookPanel } from "./look";
import { Palette, type PaletteItem } from "./palette";
import { TerminalPane, type PaneHost } from "./pane";
import { SearchBar } from "./search";
import { Studio } from "./studio";
import { applyAppearance, effectiveEffect, effectiveOpacity, isTiling } from "./theme";
import type { Config, ConfigError, StatePayload, Theme } from "./types";
import { confirmDialog, h, infoDialog, popupMenu, toast } from "./ui";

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
  view: HTMLDivElement;
}

/** Fenêtre rangée dans le groupe (et non détachée seule). */
function inTree(tab: Tab, id: number): boolean {
  return paneOrder(tab.root).includes(id);
}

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
  private studio = new Studio(this);
  private look = new LookPanel(this);
  private pendingExits = new Map<number, number | null>();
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
      const live = this.allPanes().filter((p) => p.alive).length;
      if (live > 0 && this.config().main.general.confirm_close) {
        event.preventDefault();
        const ok = await confirmDialog("Quitter Aether ?", `${live} shell${live > 1 ? "s sont" : " est"} encore en cours d'exécution et ${live > 1 ? "seront arrêtés" : "sera arrêté"}.`, "Quitter");
        if (ok) await this.win.destroy();
      }
    });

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
    await this.newTab(null);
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
    for (const p of this.allPanes()) p.applyConfig(cfg);
    this.renderTabs();
    this.renderStatus();
    this.look?.refresh();
  }

  // ------------------------------------------------------------ PaneHost

  config(): Config {
    return this.state.snapshot.config;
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
    if (tab && tab === this.tabs[this.activeTab]) {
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
          if (paneOrder(tab.root).length < 2) {
            toast("Seule fenêtre du groupe : elle reste en place.", "info", 1800);
            stop();
            return;
          }
          const r = pane.el.getBoundingClientRect();
          const w = Math.max(320, Math.round(r.width * 0.75));
          const hgt = Math.max(200, Math.round(r.height * 0.75));
          rect = { x: ev.clientX - view.left - w / 2, y: ev.clientY - view.top - 16, w, h: hgt };
          this.floatPane(tab, pane, rect);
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
    const up = () => {
      stop();
      const t = target;
      setTarget(null);
      if (moving && t) {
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
    const tab = this.tabs[this.activeTab];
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
    if (paneOrder(tab.root).length < 2) {
      toast("Seule fenêtre du groupe : ouvrez-en une autre (Alt+D) avant de la détacher.", "info", 2500);
      return;
    }
    const v = tab.view.getBoundingClientRect();
    const w = Math.round(v.width * 0.55);
    const hgt = Math.round(v.height * 0.55);
    this.floatPane(tab, pane, { x: Math.round((v.width - w) / 2), y: Math.round((v.height - hgt) / 2), w, h: hgt });
    pane.focus();
  }

  /**
   * Alt+V : détache toutes les fenêtres de l'onglet à l'endroit où elles sont,
   * pour les déplacer et les redimensionner librement ; Alt+V à nouveau les
   * regroupe dans l'ordre (que l'on change avec Alt+Shift+1…9).
   */
  private toggleFree(): void {
    const tab = this.tabs[this.activeTab];
    if (!tab) return;
    if (tab.free) {
      tab.free = false;
      tab.floating.clear();
      tab.restore.clear();
      this.renderLayout(tab);
      tab.panes.get(tab.active)?.focus();
      return;
    }
    if (tab.zoomed != null) {
      tab.zoomed = null;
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
    const tab = this.tabs[this.activeTab];
    if (tab) this.movePaneTo(tab, tab.active, n - 1);
  }

  /** Titre court de l'en-tête : les deux derniers dossiers. */
  private headTitle(p: TerminalPane): string {
    if (!p.cwd) return p.profile?.name ?? "~";
    const parts = p.cwd.split(/[\\/]/).filter(Boolean);
    if (parts.length <= 1) return p.cwd;
    return (parts.length > 2 ? "…/" : "") + parts.slice(-2).join("/");
  }

  private updateHeaders(tab: Tab): void {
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
    if (this.palette.open || this.studio.open || this.look.open) return false;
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
      const tab = this.tabs[this.activeTab];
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
      const tab = this.tabs[this.activeTab];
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
  };

  run(action: ActionId): void {
    const handler = this.handlers[action];
    if (!handler) return;
    Promise.resolve(handler()).catch((e) => toast(`${action} : ${e}`, "error"));
  }

  // -------------------------------------------------------------- onglets

  private allPanes(): TerminalPane[] {
    return this.tabs.flatMap((t) => [...t.panes.values()]);
  }

  private tabOf(pane: TerminalPane): Tab | undefined {
    return this.tabs.find((t) => t.panes.has(pane.id));
  }

  private findPaneBySession(id: number): TerminalPane | undefined {
    return this.allPanes().find((p) => p.sessionId === id);
  }

  private activePane(): TerminalPane | undefined {
    const t = this.tabs[this.activeTab];
    return t?.panes.get(t.active);
  }

  async newTab(profileId: string | null, cwd: string | null = null): Promise<void> {
    const pane = new TerminalPane(this, profileId, cwd);
    const tab: Tab = {
      id: nextTabId++,
      root: leaf(pane.id),
      panes: new Map([[pane.id, pane]]),
      active: pane.id,
      last: null,
      zoomed: null,
      floating: new Map(),
      free: false,
      restore: new Map(),
      view: h("div", { class: "tab-view" }),
    };
    this.tabs.push(tab);
    this.workspace.append(tab.view);
    this.selectTab(this.tabs.length - 1);
    this.renderLayout(tab);
    await pane.start();
    pane.focus();
  }

  selectTab(index: number): void {
    if (index < 0 || index >= this.tabs.length) return;
    this.searchBar.close();
    this.activeTab = index;
    this.tabs.forEach((t, i) => t.view.classList.toggle("active", i === index));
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
      await this.win.destroy();
      return;
    }
    this.selectTab(Math.min(index, this.tabs.length - 1));
  }

  // ------------------------------------------------------------- panneaux

  private async split(dir: Dir, profileId: string | null = null): Promise<void> {
    const tab = this.tabs[this.activeTab];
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

  async closePane(pane: TerminalPane, alreadyExited: boolean): Promise<void> {
    const tab = this.tabOf(pane);
    if (!tab) return;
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
    const tab = this.tabs[this.activeTab];
    if (!tab) return;
    this.focusPane(tab, cycle(tab.root, tab.active, step));
  }

  /** Donne le focus à un panneau de l'onglet (et quitte le zoom s'il en cache un autre). */
  private focusPane(tab: Tab, id: number): void {
    if (!tab.panes.has(id)) return;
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
    const tab = this.tabs[this.activeTab];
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
    const tab = this.tabs[this.activeTab];
    if (!tab) return;
    const id = paneOrder(tab.root)[n - 1];
    if (id != null) this.focusPane(tab, id);
  }

  private closeOthers(): void {
    const tab = this.tabs[this.activeTab];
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
      paneOrder(tab.root).forEach((id, pi) => {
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
    const tab = this.tabs[this.activeTab];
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
    const build = (node: LayoutNode): HTMLElement => {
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
        };
        document.addEventListener("mousemove", move);
        document.addEventListener("mouseup", up);
      };
      divider.ondblclick = () => {
        node.ratio = 0.5;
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
    else tab.view.replaceChildren(build(tab.root), ...floats);
    tab.view.classList.toggle("free", tab.free);
    tab.view.classList.toggle("single", tab.panes.size === 1 && !tab.free);
    tab.view.classList.toggle("zoomed", tab.zoomed != null);
    this.markActivePane(tab);
    for (const p of tab.panes.values()) p.queueFit();
    this.renderTabs();
    this.renderStatus();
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
