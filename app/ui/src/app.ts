// Espace de travail : onglets, panneaux divisés, barres, raccourcis.

import { getCurrentWindow } from "@tauri-apps/api/window";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import type { ActionId } from "./actions";
import * as ipc from "./ipc";
import { KeyMap, prettyChord } from "./keys";
import {
  clampRatio,
  cycle,
  leaf,
  moveItem,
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
  view: HTMLDivElement;
}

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
  private pendingExits = new Map<number, number | null>();
  private errors: ConfigError[] = [];
  private win = getCurrentWindow();

  private topbar = document.getElementById("topbar") as HTMLDivElement;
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
      toast("Configuration rechargée", "success", 1800);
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

    // Barre façon Waybar (bureau en tuiles) : CPU et mémoire.
    const stats = document.getElementById("bar-stats");
    const poll = () => {
      if (!stats || !isTiling(this.config())) return;
      ipc
        .systemStats()
        .then((s) => {
          stats.textContent = `cpu ${Math.round(s.cpu)} %   mém ${Math.round(s.memory)} %`;
        })
        .catch(() => (stats.textContent = ""));
    };
    poll();
    window.setInterval(poll, 3000);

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
    this.topbar.hidden = !cfg.main.topbar.enabled;
    this.statusbar.hidden = !cfg.main.statusbar.enabled;
    document.body.classList.toggle("no-topbar", !cfg.main.topbar.enabled);
    for (const p of this.allPanes()) p.applyConfig(cfg);
    this.renderTabs();
    this.renderStatus();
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

  handleKey(e: KeyboardEvent): boolean {
    if (this.palette.open || this.studio.open) return false;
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
    "tab.next": () => this.selectTab((this.activeTab + 1) % this.tabs.length),
    "tab.prev": () => this.selectTab((this.activeTab - 1 + this.tabs.length) % this.tabs.length),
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
    "pane.swap.next": () => this.swapNext(),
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
      tab.zoomed = tab.zoomed === tab.active ? null : tab.active;
      this.renderLayout(tab);
      tab.panes.get(tab.active)?.focus();
    },
    "pane.close.others": () => this.closeOthers(),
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
    "profile.menu": () => this.showPalette("profile"),
    "theme.menu": () => this.showPalette("theme"),
    "appearance.menu": () => this.showLook(),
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
    tab.root = splitPane(tab.root, current.id, pane.id, dir);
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

  private swapNext(): void {
    const tab = this.tabs[this.activeTab];
    if (!tab || tab.panes.size < 2) return;
    const other = cycle(tab.root, tab.active, 1);
    tab.root = swapPanes(tab.root, tab.active, other);
    this.renderLayout(tab);
    tab.panes.get(tab.active)?.focus();
  }

  private markActivePane(tab: Tab): void {
    const order = paneOrder(tab.root);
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
    if (tab.zoomed != null && !tab.panes.has(tab.zoomed)) tab.zoomed = null;
    tab.view.replaceChildren(tab.zoomed != null ? tab.panes.get(tab.zoomed)!.el : build(tab.root));
    tab.view.classList.toggle("single", tab.panes.size === 1);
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
    // Les boutons ne prennent pas le focus au clic : le terminal le garde.
    for (const bar of [this.topbar, this.statusbar]) {
      bar.addEventListener("mousedown", (e) => {
        if ((e.target as HTMLElement).closest("button")) e.preventDefault();
      });
    }
    document.getElementById("drag-zone")!.addEventListener("dblclick", () => void this.win.toggleMaximize());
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
    right.push(seg("muted link", `◐ ${Math.round(effectiveOpacity(cfg, this.theme) * 100)} %`, "Opacité des fenêtres (Ctrl+Alt+↑/↓) — cliquer : menu Apparence", () => this.run("appearance.menu")));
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

  private setLook(key: string, value: ipc.LookValue, label?: string): Promise<void> {
    return this.setLooks([[key, value]], label);
  }

  private setLooks(entries: [string, ipc.LookValue][], label?: string): Promise<void> {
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
  private async setOpacity(value: number, label?: string): Promise<void> {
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

  /** Menu Apparence : style des fenêtres, transparence, effet, barres. */
  private showLook(): void {
    const cfg = this.config();
    const w = cfg.appearance.window;
    const opacity = effectiveOpacity(cfg, this.theme);
    const items: PaletteItem[] = [];
    const tiling = isTiling(cfg);
    items.push({
      group: "Mode",
      label: "Bureau en tuiles façon Arch — fenêtres flottantes et transparentes, barre Waybar, Ctrl+Q ferme",
      hint: tiling ? "actuel" : undefined,
      run: () =>
        void this.setLooks(
          [
            ["mode", "tiling"],
            ["window.gap", 10],
            ["window.radius", 10],
            ["topbar.enabled", true],
            ["prompt.style", "capsule"],
          ],
          "Bureau en tuiles : Alt+D / Alt+Shift+D divisent, Ctrl+Q ferme, Ctrl+1…9 change d'espace.",
        ),
    });
    items.push({
      group: "Mode",
      label: "Fenêtre classique — barre d'onglets, boutons de fenêtre",
      hint: tiling ? undefined : "actuel",
      run: () => void this.setLooks([["mode", "classic"]]),
    });
    const styles: [string, string][] = [
      ["glass", "verre, bord fin"],
      ["brackets", "bord invisible, crochets aux coins"],
      ["outline", "presque aucun fond, un trait"],
      ["neon", "halo autour de la fenêtre active"],
      ["frost", "verre clair flouté"],
      ["solid", "opaque, coins arrondis"],
    ];
    for (const [id, hint] of styles) {
      items.push({ group: "Fenêtres", label: `Style ${id} — ${hint}`, hint: w.style === id ? "actuel" : undefined, run: () => void this.setLook("window.style", id) });
    }
    for (const pct of [100, 90, 80, 70, 60, 50, 40, 35, 30, 20, 10]) {
      const here = Math.round(opacity * 100) === pct;
      items.push({
        group: "Opacité",
        label: `${pct} %${pct === 100 ? " (opaque)" : pct <= 20 ? " (presque transparent)" : ""}`,
        hint: here ? "actuel" : undefined,
        run: () => void this.setOpacity(pct / 100),
      });
    }
    const effects: [string, string][] = [
      ["none", "aucun : le fond d'écran se voit net"],
      ["acrylic", "acrylique : fond d'écran flouté"],
      ["mica", "Mica : fond opaque teinté, sans transparence (Windows 11)"],
      ["blur", "flou"],
    ];
    const effect = this.effectiveEffect();
    for (const [id, label] of effects) {
      items.push({ group: "Effet", label: `Effet ${label}`, hint: effect === id ? "actuel" : undefined, run: () => void this.setLook("window.effect", id) });
    }
    const top = cfg.main.topbar;
    items.push({ group: "Barre haut", label: "Capsules flottantes (onglets numérotés, heure)", hint: top.enabled && top.style === "pills" ? "actuel" : undefined, run: () => void this.setLooks([["topbar.enabled", true], ["topbar.style", "pills"]]) });
    items.push({ group: "Barre haut", label: "Barre d'onglets classique", hint: top.enabled && top.style === "tabs" ? "actuel" : undefined, run: () => void this.setLooks([["topbar.enabled", true], ["topbar.style", "tabs"]]) });
    for (const [r, label] of [[0, "droits"], [4, "légèrement arrondis"], [10, "arrondis"], [14, "très arrondis"], [20, "bulles"]] as const) {
      items.push({ group: "Coins", label: `Coins ${label} (${r} px)`, hint: w.radius === r ? "actuel" : undefined, run: () => void this.setLook("window.radius", r) });
    }
    const sb = cfg.main.statusbar.enabled;
    items.push({ group: "Barre bas", label: sb ? "Masquer la barre d'état" : "Afficher la barre d'état", run: () => void this.setLook("statusbar.enabled", !sb) });
    const prompts = ["capsule", "slant", "hairline", "ghost", "rail", "tags", "twoline", "powerline", "pills", "minimal", "brackets", "breadcrumb", "box", "badge", "classic"];
    const currentPrompt = cfg.appearance.prompt.style ?? this.theme.prompt.style;
    for (const id of prompts) {
      items.push({ group: "Barre shell", label: `Ligne de commande ${id}`, hint: currentPrompt === id ? "actuel" : undefined, run: () => void this.setLook("prompt.style", id, "Visible au prochain prompt (Entrée)") });
    }
    this.palette.show(items, "Apparence… (style, opacité, effet, barres)");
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
