// Vue d'ensemble des espaces (façon « overview » de Hyprland / GNOME) : une
// carte par espace avec la disposition des fenêtres et leur contenu en
// miniature, rafraîchi tant que la vue est ouverte.
//
// Clic ou Entrée : aller à l'espace ; clic sur une fenêtre : y aller
// directement ; glisser une fenêtre sur une autre carte : l'y déplacer ;
// carte « + » : nouvel espace. Flèches et 1 à 9 au clavier, Échap pour fermer.

import type { Rect } from "./layout";
import { h } from "./ui";

export interface OverviewPane {
  id: number;
  title: string;
  /** Position dans l'espace, en proportions (0 à 1). */
  rect: Rect;
  /** Lignes visibles du terminal (texte brut). */
  lines: string[];
  active: boolean;
  exited: boolean;
  floating: boolean;
  /** Couleur d'une règle de fenêtre (bordure), si elle en donne une. */
  border: string | null;
  label: string | null;
}

export interface OverviewSpace {
  name: string;
  active: boolean;
  panes: OverviewPane[];
  /** Fenêtres cachées dans des groupes à onglets. */
  hidden: number;
}

export interface OverviewHost {
  spaces(): OverviewSpace[];
  /** Rapport largeur / hauteur de la zone des fenêtres. */
  aspect(): number;
  go(space: number): void;
  goPane(space: number, pane: number): void;
  /** `to` = nombre d'espaces : nouvel espace. */
  movePane(pane: number, from: number, to: number): void;
  newSpace(): void;
}

/** Colonnes de la grille de cartes selon leur nombre. */
export function gridColumns(count: number): number {
  if (count <= 2) return count;
  if (count <= 4) return 2;
  if (count <= 9) return 3;
  return 4;
}

/** Déplacement au clavier dans la grille (le dernier élément est la carte « + »). */
export function moveSelection(sel: number, key: string, count: number, cols: number): number {
  switch (key) {
    case "ArrowLeft":
      return Math.max(0, sel - 1);
    case "ArrowRight":
      return Math.min(count - 1, sel + 1);
    case "ArrowUp":
      return sel - cols >= 0 ? sel - cols : sel;
    case "ArrowDown":
      return sel + cols < count ? sel + cols : Math.min(count - 1, sel === count - 1 ? sel : count - 1);
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return sel;
  }
}

export class Overview {
  open = false;
  private root: HTMLElement | null = null;
  private grid: HTMLElement | null = null;
  private timer = 0;
  private sel = 0;
  private dragging: { pane: number; from: number } | null = null;
  private readonly onKey = (e: KeyboardEvent) => this.key(e);

  constructor(private host: OverviewHost) {}

  toggle(): void {
    if (this.open) this.close();
    else this.show();
  }

  show(): void {
    if (this.open) return;
    this.open = true;
    const spaces = this.host.spaces();
    this.sel = Math.max(0, spaces.findIndex((s) => s.active));
    this.grid = h("div", { class: "ov-grid" });
    const hint = h("div", { class: "ov-hint" }, "Entrée ou clic : aller · glisser une fenêtre sur un espace : l'y déplacer · 1–9 · Échap");
    this.root = h("div", { class: "overview", role: "dialog", "aria-label": "Vue d'ensemble des espaces" }, h("div", { class: "ov-title" }, "Espaces"), this.grid, hint);
    this.root.addEventListener("mousedown", (e) => {
      if (e.target === this.root) this.close();
    });
    document.body.append(this.root);
    document.addEventListener("keydown", this.onKey, true);
    this.render();
    requestAnimationFrame(() => this.root?.classList.add("in"));
    // Miniatures vivantes : le contenu des terminaux change pendant qu'on regarde.
    this.timer = window.setInterval(() => {
      if (!this.dragging) this.render();
    }, 700);
  }

  close(): void {
    if (!this.open) return;
    this.open = false;
    window.clearInterval(this.timer);
    document.removeEventListener("keydown", this.onKey, true);
    const el = this.root;
    this.root = null;
    this.grid = null;
    if (!el) return;
    el.classList.remove("in");
    window.setTimeout(() => el.remove(), 160);
  }

  private key(e: KeyboardEvent): void {
    if (!this.open) return;
    e.preventDefault();
    e.stopPropagation();
    const spaces = this.host.spaces();
    const count = spaces.length + 1;
    if (e.key === "Escape") return this.close();
    if (e.key === "Enter" || e.key === " ") return this.pick(this.sel, spaces.length);
    if (/^[1-9]$/.test(e.key)) {
      const n = Number(e.key) - 1;
      if (n < spaces.length) return this.pick(n, spaces.length);
      return;
    }
    const next = moveSelection(this.sel, e.key, count, gridColumns(count));
    if (next !== this.sel) {
      this.sel = next;
      this.render();
    }
  }

  private pick(i: number, count: number): void {
    this.close();
    if (i >= count) this.host.newSpace();
    else this.host.go(i);
  }

  private render(): void {
    const grid = this.grid;
    if (!grid) return;
    const spaces = this.host.spaces();
    const count = spaces.length + 1;
    this.sel = Math.min(this.sel, count - 1);
    const cols = gridColumns(count);
    grid.style.setProperty("--ov-cols", String(cols));
    grid.style.setProperty("--ov-aspect", String(this.host.aspect()));
    const cards = spaces.map((s, i) => this.card(s, i));
    const plus = h("button", { class: `ov-card ov-new${this.sel === spaces.length ? " sel" : ""}`, type: "button", title: "Nouvel espace" }, h("div", { class: "ov-screen" }, h("span", { class: "ov-plus" }, "+")), h("div", { class: "ov-name" }, "Nouvel espace"));
    plus.addEventListener("click", () => this.pick(spaces.length, spaces.length));
    this.dropTarget(plus, spaces.length);
    cards.push(plus);
    grid.replaceChildren(...cards);
  }

  private card(s: OverviewSpace, i: number): HTMLElement {
    const screen = h("div", { class: "ov-screen" });
    for (const p of s.panes) {
      const pre = h("pre", { class: "ov-text" }, p.lines.join("\n"));
      const box = h(
        "div",
        {
          class: `ov-pane${p.active ? " active" : ""}${p.exited ? " exited" : ""}${p.floating ? " floating" : ""}`,
          draggable: "true",
          title: `${p.title} — glisser vers un autre espace pour l'y déplacer`,
        },
        h("div", { class: "ov-ptitle" }, p.label ? `${p.label} · ${p.title}` : p.title),
        pre,
      );
      Object.assign(box.style, { left: `${p.rect.x * 100}%`, top: `${p.rect.y * 100}%`, width: `${p.rect.w * 100}%`, height: `${p.rect.h * 100}%` });
      if (p.border) box.style.setProperty("--ov-border", p.border);
      box.addEventListener("click", (e) => {
        e.stopPropagation();
        this.close();
        this.host.goPane(i, p.id);
      });
      box.addEventListener("dragstart", (e) => {
        this.dragging = { pane: p.id, from: i };
        e.dataTransfer?.setData("text/plain", String(p.id));
        if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
        box.classList.add("dragging");
      });
      box.addEventListener("dragend", () => {
        this.dragging = null;
        box.classList.remove("dragging");
        this.root?.querySelectorAll(".drop").forEach((el) => el.classList.remove("drop"));
      });
      screen.append(box);
    }
    if (s.panes.length === 0) screen.append(h("span", { class: "ov-empty" }, "vide"));
    const count = s.panes.length + s.hidden;
    const name = h("div", { class: "ov-name" }, h("b", {}, String(i + 1)), ` ${s.name}`, h("span", { class: "ov-count" }, `${count} fenêtre${count > 1 ? "s" : ""}`));
    const card = h("button", { class: `ov-card${s.active ? " current" : ""}${this.sel === i ? " sel" : ""}`, type: "button" }, screen, name);
    card.addEventListener("click", () => this.pick(i, Infinity));
    this.dropTarget(card, i);
    return card;
  }

  private dropTarget(el: HTMLElement, index: number): void {
    el.addEventListener("dragover", (e) => {
      if (!this.dragging || this.dragging.from === index) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
      el.classList.add("drop");
    });
    el.addEventListener("dragleave", () => el.classList.remove("drop"));
    el.addEventListener("drop", (e) => {
      e.preventDefault();
      el.classList.remove("drop");
      const d = this.dragging;
      this.dragging = null;
      if (!d || d.from === index) return;
      this.host.movePane(d.pane, d.from, index);
      this.sel = Math.min(index, this.host.spaces().length - 1);
      this.render();
    });
  }
}
