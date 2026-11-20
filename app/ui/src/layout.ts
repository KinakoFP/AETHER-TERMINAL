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
