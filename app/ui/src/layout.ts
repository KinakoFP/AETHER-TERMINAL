// Arbre de disposition des panneaux d'un onglet (fonctions pures).
//
// "row"    : enfants côte à côte  → division verticale (séparateur vertical)
// "column" : enfants empilés      → division horizontale (séparateur horizontal)

export type Dir = "row" | "column";

export type LayoutNode =
  | { type: "leaf"; pane: number }
  | { type: "split"; dir: Dir; ratio: number; a: LayoutNode; b: LayoutNode };

export const leaf = (pane: number): LayoutNode => ({ type: "leaf", pane });

/** Panneaux dans l'ordre de lecture (gauche→droite, haut→bas). */
export function panes(node: LayoutNode): number[] {
  return node.type === "leaf" ? [node.pane] : [...panes(node.a), ...panes(node.b)];
}

/** Divise le panneau `target` ; le nouveau panneau se place après (droite ou dessous). */
export function splitPane(node: LayoutNode, target: number, created: number, dir: Dir): LayoutNode {
  if (node.type === "leaf") {
    return node.pane === target ? { type: "split", dir, ratio: 0.5, a: node, b: leaf(created) } : node;
  }
  return { ...node, a: splitPane(node.a, target, created, dir), b: splitPane(node.b, target, created, dir) };
}

/** Retire un panneau ; son voisin prend la place libérée. `null` si l'arbre devient vide. */
export function removePane(node: LayoutNode, target: number): LayoutNode | null {
  if (node.type === "leaf") return node.pane === target ? null : node;
  const a = removePane(node.a, target);
  const b = removePane(node.b, target);
  if (!a) return b;
  if (!b) return a;
  return { ...node, a, b };
}

/** Échange deux panneaux de place. */
export function swapPanes(node: LayoutNode, x: number, y: number): LayoutNode {
  if (node.type === "leaf") {
    if (node.pane === x) return leaf(y);
    if (node.pane === y) return leaf(x);
    return node;
  }
  return { ...node, a: swapPanes(node.a, x, y), b: swapPanes(node.b, x, y) };
}

/** Panneau voisin dans l'ordre de lecture, en boucle. */
export function cycle(node: LayoutNode, current: number, step: 1 | -1): number {
  const list = panes(node);
  const i = list.indexOf(current);
  if (i < 0) return list[0];
  return list[(i + step + list.length) % list.length];
}

export function clampRatio(r: number): number {
  return Math.min(0.9, Math.max(0.1, r));
}

/** Déplace un élément d'une liste (onglets). */
export function moveItem<T>(list: T[], from: number, to: number): T[] {
  if (from < 0 || from >= list.length) return list.slice();
  const target = Math.max(0, Math.min(list.length - 1, to));
  const copy = list.slice();
  const [item] = copy.splice(from, 1);
  copy.splice(target, 0, item);
  return copy;
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type Direction = "left" | "right" | "up" | "down";

/**
 * Panneau voisin dans une direction, d'après la position à l'écran : parmi
 * les panneaux situés de ce côté, celui qui chevauche le plus l'axe du
 * panneau courant, puis le plus proche. `null` s'il n'y en a pas.
 */
export function neighbor(rects: Map<number, Rect>, current: number, dir: Direction): number | null {
  const c = rects.get(current);
  if (!c) return null;
  const eps = 2;
  let best: { id: number; overlap: number; dist: number } | null = null;
  for (const [id, r] of rects) {
    if (id === current) continue;
    let dist: number;
    let overlap: number;
    if (dir === "left" || dir === "right") {
      dist = dir === "left" ? c.x - (r.x + r.w) : r.x - (c.x + c.w);
      overlap = Math.min(c.y + c.h, r.y + r.h) - Math.max(c.y, r.y);
    } else {
      dist = dir === "up" ? c.y - (r.y + r.h) : r.y - (c.y + c.h);
      overlap = Math.min(c.x + c.w, r.x + r.w) - Math.max(c.x, r.x);
    }
    if (dist < -eps) continue;
    if (overlap <= 0) continue;
    if (!best || dist < best.dist - eps || (Math.abs(dist - best.dist) <= eps && overlap > best.overlap)) {
      best = { id, overlap, dist };
    }
  }
  return best?.id ?? null;
}

/** Même disposition, mais les panneaux sont placés dans `order` (ordre de lecture). */
export function relabel(node: LayoutNode, order: number[]): LayoutNode {
  let i = 0;
  const walk = (n: LayoutNode): LayoutNode => (n.type === "leaf" ? leaf(order[i++] ?? n.pane) : { ...n, a: walk(n.a), b: walk(n.b) });
  return walk(node);
}

/**
 * Déplace un panneau à la position `to` (0 = premier) ; les autres glissent
 * d'un rang. La disposition (tailles, découpes) ne change pas : seuls les
 * panneaux changent de place. Ex. 5 panneaux, le 1ᵉʳ vers la 5ᵉ place :
 * [1,2,3,4,5] → [2,3,4,5,1].
 */
export function movePane(node: LayoutNode, id: number, to: number): LayoutNode {
  const list = panes(node);
  const from = list.indexOf(id);
  if (from < 0) return node;
  return relabel(node, moveItem(list, from, to));
}

/** Position décalée pour une nouvelle fenêtre libre (en cascade, dans la zone). */
export function cascade(from: Rect, area: { width: number; height: number }, step = 28): Rect {
  let x = from.x + step;
  let y = from.y + step;
  if (x + from.w > area.width) x = Math.max(0, step);
  if (y + from.h > area.height) y = Math.max(0, step);
  return { x, y, w: from.w, h: from.h };
}
