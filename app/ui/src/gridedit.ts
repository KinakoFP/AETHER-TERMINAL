// Opérations de l'éditeur visuel de dispositions (fonctions pures).
//
// Un espace en cours d'édition est un arbre de divisions dont les feuilles
// sont des cases nommées (le même format que celui calculé par le backend
// depuis une grille de layouts.toml), plus le contenu de chaque case.

import { arranged, leaf, splitPane, toGrid, type LayoutNode } from "./layout";
import type { CellDef, GridNode, WorkspaceDef } from "./types";

export interface EditSpace {
  tree: GridNode;
  cells: Record<string, CellDef>;
}

export const emptyCell = (): CellDef => ({ command: null, cwd: null, profile: null });

export function cellNames(n: GridNode): string[] {
  return n.type === "cell" ? [n.name] : [...cellNames(n.a), ...cellNames(n.b)];
}

/** Premier nom libre : c1, c2… */
export function freeName(tree: GridNode): string {
  const used = new Set(cellNames(tree));
  let i = 1;
  while (used.has(`c${i}`)) i++;
  return `c${i}`;
}

/** Coupe une case en deux : `row` = côte à côte, `column` = l'une sous l'autre. */
export function splitCell(tree: GridNode, name: string, dir: "row" | "column", created: string): GridNode {
  if (tree.type === "cell") {
    return tree.name === name ? { type: "split", dir, ratio: 0.5, a: tree, b: { type: "cell", name: created } } : tree;
  }
  return { ...tree, a: splitCell(tree.a, name, dir, created), b: splitCell(tree.b, name, dir, created) };
}

/** Retire une case ; sa voisine prend la place. `null` si c'était la dernière. */
export function removeCell(tree: GridNode, name: string): GridNode | null {
  if (tree.type === "cell") return tree.name === name ? null : tree;
  const a = removeCell(tree.a, name);
  const b = removeCell(tree.b, name);
  if (!a) return b;
  if (!b) return a;
  return { ...tree, a, b };
}

/** Copie profonde (les brouillons de l'éditeur ne touchent jamais la configuration). */
export function cloneSpace(s: EditSpace): EditSpace {
  return JSON.parse(JSON.stringify(s));
}

/** Espace de layouts.toml → espace éditable (les listes de fenêtres deviennent une grille). */
export function fromWorkspace(ws: WorkspaceDef): EditSpace {
  if (ws.tree) {
    const tree = JSON.parse(JSON.stringify(ws.tree)) as GridNode;
    const cells: Record<string, CellDef> = {};
    for (const n of cellNames(tree)) cells[n] = { ...emptyCell(), ...(ws.cells[n] ?? {}) };
    return { tree, cells };
  }
  const specs = ws.pane.length ? ws.pane : [emptyCell()];
  let root: LayoutNode = leaf(1);
  for (let i = 2; i <= specs.length; i++) root = splitPane(root, i - 1, i, i % 2 ? "column" : "row");
  if (ws.arrangement && ws.arrangement !== "dwindle") root = arranged(root, ws.arrangement, 0.55);
  const conv = (n: LayoutNode): GridNode =>
    n.type === "leaf" ? { type: "cell", name: `c${n.pane}` } : { type: "split", dir: n.dir, ratio: n.ratio, a: conv(n.a), b: conv(n.b) };
  const cells: Record<string, CellDef> = {};
  specs.forEach((sp, i) => (cells[`c${i + 1}`] = { command: sp.command, cwd: sp.cwd ?? ws.cwd, profile: sp.profile }));
  return { tree: conv(root), cells };
}

/** Espace éditable → grille pour layouts.toml. */
export function toSaved(s: EditSpace): {
  name: string;
  grid: string[];
  columns: number[];
  rows: number[];
  cells: Record<string, { command: string | null; cwd: string | null; profile: string | null }>;
} {
  const names = cellNames(s.tree);
  const conv = (n: GridNode): LayoutNode =>
    n.type === "cell" ? leaf(names.indexOf(n.name) + 1) : { type: "split", dir: n.dir, ratio: n.ratio, a: conv(n.a), b: conv(n.b) };
  const g = toGrid(conv(s.tree), (p) => names[p - 1]);
  const cells: Record<string, { command: string | null; cwd: string | null; profile: string | null }> = {};
  for (const n of names) {
    const c = s.cells[n] ?? emptyCell();
    cells[n] = { command: c.command?.trim() || null, cwd: c.cwd?.trim() || null, profile: c.profile || null };
  }
  return { name: "", ...g, cells };
}

/** Grille de n × m cases égales (raccourci de l'éditeur). */
export function gridOf(cols: number, rows: number, start = 1): GridNode {
  let i = start;
  const row = (): GridNode => {
    const mk = (k: number): GridNode => (k === 1 ? { type: "cell", name: `c${i++}` } : { type: "split", dir: "row", ratio: 1 / k, a: { type: "cell", name: `c${i++}` }, b: mk(k - 1) });
    return mk(cols);
  };
  const col = (k: number): GridNode => (k === 1 ? row() : { type: "split", dir: "column", ratio: 1 / k, a: row(), b: col(k - 1) });
  return col(rows);
}

/** « Mon Bureau 2 » → « mon-bureau-2 » (identifiant de layouts.toml). */
export function slug(s: string): string {
  return s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 40);
}
