// Arbre de disposition des panneaux d'un onglet (fonctions pures).
//
// "row"    : enfants côte à côte  → division verticale (séparateur vertical)
// "column" : enfants empilés      → division horizontale (séparateur horizontal)

export type Dir = "row" | "column";

/**
 * Une feuille est une case de l'écran. Elle peut contenir un groupe à onglets
 * (`stack`, façon groupes de Hyprland) : plusieurs fenêtres dans la même
 * case, `pane` étant celle affichée.
 */
export type Leaf = { type: "leaf"; pane: number; stack?: number[] };
export type LayoutNode = Leaf | { type: "split"; dir: Dir; ratio: number; a: LayoutNode; b: LayoutNode };

const cell = (pane: number): Leaf => ({ type: "leaf", pane });
export const leaf = (pane: number): LayoutNode => cell(pane);

/** Façon de ranger les cases d'un espace. */
export type Arrangement = "dwindle" | "master" | "columns";

/** Fenêtres affichées, dans l'ordre de lecture (gauche→droite, haut→bas). */
export function panes(node: LayoutNode): number[] {
  return node.type === "leaf" ? [node.pane] : [...panes(node.a), ...panes(node.b)];
}

/** Toutes les fenêtres rangées, y compris celles cachées dans un groupe à onglets. */
export function allPanes(node: LayoutNode): number[] {
  return leaves(node).flatMap((l) => l.stack ?? [l.pane]);
}

/** Cases dans l'ordre de lecture. */
export function leaves(node: LayoutNode): Leaf[] {
  return node.type === "leaf" ? [node] : [...leaves(node.a), ...leaves(node.b)];
}

const holds = (l: Leaf, id: number) => l.pane === id || !!l.stack?.includes(id);

/** Case qui contient la fenêtre (affichée ou dans le groupe). */
export function leafOf(node: LayoutNode, id: number): Leaf | null {
  return leaves(node).find((l) => holds(l, id)) ?? null;
}

/** Divise la case de `target` ; le nouveau panneau se place après (droite ou dessous). */
export function splitPane(node: LayoutNode, target: number, created: number, dir: Dir): LayoutNode {
  if (node.type === "leaf") {
    return holds(node, target) ? { type: "split", dir, ratio: 0.5, a: node, b: cell(created) } : node;
  }
  return { ...node, a: splitPane(node.a, target, created, dir), b: splitPane(node.b, target, created, dir) };
}

/** Retire un panneau ; son voisin prend la place libérée. `null` si l'arbre devient vide. */
export function removePane(node: LayoutNode, target: number): LayoutNode | null {
  if (node.type === "leaf") {
    if (node.stack?.includes(target)) {
      const rest = node.stack.filter((id) => id !== target);
      const i = node.stack.indexOf(target);
      const shown = node.pane === target ? rest[Math.min(i, rest.length - 1)] : node.pane;
      return rest.length > 1 ? { type: "leaf", pane: shown, stack: rest } : leaf(rest[0]);
    }
    return node.pane === target ? null : node;
  }
  const a = removePane(node.a, target);
  const b = removePane(node.b, target);
  if (!a) return b;
  if (!b) return a;
  return { ...node, a, b };
}

/** Remplace chaque case par `f(case)`. */
function mapLeaves(node: LayoutNode, f: (l: Leaf) => Leaf): LayoutNode {
  return node.type === "leaf" ? f(node) : { ...node, a: mapLeaves(node.a, f), b: mapLeaves(node.b, f) };
}

/** Échange deux cases de place (avec leur groupe éventuel). */
export function swapPanes(node: LayoutNode, x: number, y: number): LayoutNode {
  const lx = leafOf(node, x);
  const ly = leafOf(node, y);
  if (!lx || !ly || lx === ly) return node;
  return mapLeaves(node, (l) => (l === lx ? ly : l === ly ? lx : l));
}

/**
 * Met `joiner` dans le groupe à onglets de la case de `target` (créé au
 * besoin) ; `joiner` quitte sa propre case et devient l'onglet affiché.
 */
export function groupInto(node: LayoutNode, target: number, joiner: number): LayoutNode {
  if (target === joiner || !leafOf(node, target)) return node;
  const rest = leafOf(node, joiner) ? removePane(node, joiner) : node;
  if (!rest) return node;
  return mapLeaves(rest, (l) => (holds(l, target) ? { type: "leaf", pane: joiner, stack: [...(l.stack ?? [l.pane]), joiner] } : l));
}

/** Défait le groupe de `id` : chaque onglet retrouve sa propre case, à droite. */
export function ungroup(node: LayoutNode, id: number): LayoutNode {
  const l = leafOf(node, id);
  if (!l?.stack) return node;
  const members = l.stack;
  let out = mapLeaves(node, (x) => (x === l ? cell(members[0]) : x));
  for (let i = 1; i < members.length; i++) out = splitPane(out, members[i - 1], members[i], "row");
  return out;
}

/** Affiche l'onglet `id` de son groupe. */
export function showInStack(node: LayoutNode, id: number): LayoutNode {
  return mapLeaves(node, (l) => (l.stack?.includes(id) ? { ...l, pane: id } : l));
}

/** Défait tous les groupes. */
export function flatten(node: LayoutNode): LayoutNode {
  let out = node;
  for (const l of leaves(node)) if (l.stack) out = ungroup(out, l.pane);
  return out;
}

/** Cases en chaîne de tailles égales dans une direction. */
function chain(list: Leaf[], dir: Dir): LayoutNode {
  if (list.length === 1) return list[0];
  return { type: "split", dir, ratio: 1 / list.length, a: list[0], b: chain(list.slice(1), dir) };
}

/**
 * Arbre affiché selon la disposition : `dwindle` garde l'arbre tel quel,
 * `master` met la première case à gauche (part `ratio`) et empile les autres,
 * `columns` met toutes les cases côte à côte.
 */
export function arranged(node: LayoutNode, kind: Arrangement, ratio = 0.55): LayoutNode {
  if (kind === "dwindle") return node;
  const list = leaves(node);
  if (list.length === 1) return list[0];
  if (kind === "columns") return chain(list, "row");
  return { type: "split", dir: "row", ratio: clampRatio(ratio), a: list[0], b: chain(list.slice(1), "column") };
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

/** Même disposition, mais les cases sont placées dans `order` (fenêtres affichées, ordre de lecture). */
export function relabel(node: LayoutNode, order: number[]): LayoutNode {
  const byPane = new Map(leaves(node).map((l) => [l.pane, l]));
  let i = 0;
  return mapLeaves(node, (l) => byPane.get(order[i++]) ?? l);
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

/** Même arbre, chaque numéro de fenêtre passé par `f` (restauration de session). */
export function mapIds(node: LayoutNode, f: (id: number) => number): LayoutNode {
  return mapLeaves(node, (l) => (l.stack ? { type: "leaf", pane: f(l.pane), stack: l.stack.map(f) } : cell(f(l.pane))));
}

/** Arbre lu depuis un fichier : vérifié avant usage (null s'il est abîmé). */
export function sanitize(raw: unknown): LayoutNode | null {
  const n = raw as Record<string, unknown> | null;
  if (!n || typeof n !== "object") return null;
  if (n.type === "leaf") {
    if (typeof n.pane !== "number") return null;
    const stack = Array.isArray(n.stack) && n.stack.length > 1 && n.stack.every((x) => typeof x === "number") ? (n.stack as number[]) : undefined;
    if (stack && !stack.includes(n.pane)) return null;
    return stack ? { type: "leaf", pane: n.pane, stack } : cell(n.pane);
  }
  if (n.type === "split" && (n.dir === "row" || n.dir === "column") && typeof n.ratio === "number") {
    const a = sanitize(n.a);
    const b = sanitize(n.b);
    return a && b ? { type: "split", dir: n.dir, ratio: clampRatio(n.ratio), a, b } : null;
  }
  return null;
}

/**
 * Arbre → grille (pour enregistrer une disposition dans layouts.toml) :
 * chaque frontière de case devient une ligne de la grille, les tailles
 * deviennent des largeurs et hauteurs relatives. `name` nomme chaque case.
 */
export function toGrid(node: LayoutNode, name: (pane: number) => string): { grid: string[]; columns: number[]; rows: number[] } {
  const rects: { pane: number; x0: number; y0: number; x1: number; y1: number }[] = [];
  const walk = (n: LayoutNode, x0: number, y0: number, x1: number, y1: number) => {
    if (n.type === "leaf") {
      rects.push({ pane: n.pane, x0, y0, x1, y1 });
      return;
    }
    if (n.dir === "row") {
      const xm = x0 + (x1 - x0) * n.ratio;
      walk(n.a, x0, y0, xm, y1);
      walk(n.b, xm, y0, x1, y1);
    } else {
      const ym = y0 + (y1 - y0) * n.ratio;
      walk(n.a, x0, y0, x1, ym);
      walk(n.b, x0, ym, x1, y1);
    }
  };
  walk(node, 0, 0, 1, 1);
  const cuts = (vals: number[]) => [...new Set(vals.map((v) => Math.round(v * 10000) / 10000))].sort((a, b) => a - b);
  const xs = cuts(rects.flatMap((r) => [r.x0, r.x1]));
  const ys = cuts(rects.flatMap((r) => [r.y0, r.y1]));
  const sizes = (c: number[]) => c.slice(1).map((v, i) => Math.round((v - c[i]) * 10000) / 100);
  const at = (x: number, y: number) => rects.find((r) => x > r.x0 && x < r.x1 && y > r.y0 && y < r.y1)!;
  const names = new Map(rects.map((r) => [r.pane, name(r.pane)]));
  const width = Math.max(...[...names.values()].map((n) => n.length));
  const grid = ys.slice(1).map((y, j) =>
    xs
      .slice(1)
      .map((x, i) => names.get(at((xs[i] + x) / 2, (ys[j] + y) / 2).pane)!.padEnd(width))
      .join(" ")
      .trimEnd(),
  );
  return { grid, columns: sizes(xs), rows: sizes(ys) };
}

/**
 * Place de chaque fenêtre affichée dans un rectangle (proportions de l'écran
 * par défaut). Dans un groupe à onglets, seule la fenêtre affichée compte.
 */
export function layoutRects(node: LayoutNode, area: Rect = { x: 0, y: 0, w: 1, h: 1 }): Map<number, Rect> {
  const out = new Map<number, Rect>();
  const walk = (n: LayoutNode, r: Rect) => {
    if (n.type === "leaf") {
      out.set(n.pane, r);
      return;
    }
    const ratio = clampRatio(n.ratio);
    if (n.dir === "row") {
      const wa = r.w * ratio;
      walk(n.a, { x: r.x, y: r.y, w: wa, h: r.h });
      walk(n.b, { x: r.x + wa, y: r.y, w: r.w - wa, h: r.h });
    } else {
      const ha = r.h * ratio;
      walk(n.a, { x: r.x, y: r.y, w: r.w, h: ha });
      walk(n.b, { x: r.x, y: r.y + ha, w: r.w, h: r.h - ha });
    }
  };
  walk(node, area);
  return out;
}
