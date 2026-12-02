import { describe, expect, it } from "vitest";
import { cycle, leaf, moveItem, panes, removePane, splitPane, swapPanes, clampRatio, neighbor, layoutRects, type LayoutNode } from "../src/layout";

describe("layout", () => {
  it("divise et liste les panneaux dans l'ordre", () => {
    let t = leaf(1);
    t = splitPane(t, 1, 2, "row");
    t = splitPane(t, 1, 3, "column");
    expect(panes(t)).toEqual([1, 3, 2]);
    expect(t.type === "split" && t.dir).toBe("row");
  });

  it("retire un panneau et remonte son voisin", () => {
    let t = splitPane(splitPane(leaf(1), 1, 2, "row"), 2, 3, "column");
    t = removePane(t, 2)!;
    expect(panes(t)).toEqual([1, 3]);
    t = removePane(t, 1)!;
    expect(t).toEqual(leaf(3));
    expect(removePane(t, 3)).toBeNull();
  });

  it("parcourt et échange", () => {
    const t = splitPane(splitPane(leaf(1), 1, 2, "row"), 2, 3, "row");
    expect(cycle(t, 3, 1)).toBe(1);
    expect(cycle(t, 1, -1)).toBe(3);
    expect(panes(swapPanes(t, 1, 3))).toEqual([3, 2, 1]);
  });

  it("borne les ratios et déplace les onglets", () => {
    expect(clampRatio(0)).toBe(0.1);
    expect(clampRatio(2)).toBe(0.9);
    expect(moveItem(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
    expect(moveItem(["a", "b", "c"], 2, -5)).toEqual(["c", "a", "b"]);
  });
});

describe("neighbor", () => {
  // ┌───┬───┐
  // │ 1 │ 2 │
  // │   ├───┤
  // │   │ 3 │
  // └───┴───┘
  const rects = new Map([
    [1, { x: 0, y: 0, w: 100, h: 200 }],
    [2, { x: 106, y: 0, w: 100, h: 97 }],
    [3, { x: 106, y: 103, w: 100, h: 97 }],
  ]);
  it("moves in each direction", () => {
    expect(neighbor(rects, 1, "right")).toBe(2);
    expect(neighbor(rects, 2, "down")).toBe(3);
    expect(neighbor(rects, 3, "up")).toBe(2);
    expect(neighbor(rects, 3, "left")).toBe(1);
  });
  it("returns null at the edge", () => {
    expect(neighbor(rects, 1, "left")).toBeNull();
    expect(neighbor(rects, 2, "up")).toBeNull();
  });
});

import { cascade, movePane, relabel } from "../src/layout";

describe("réorganisation", () => {
  const five = splitPane(splitPane(splitPane(splitPane(leaf(1), 1, 2, "row"), 2, 3, "column"), 1, 4, "column"), 3, 5, "row");

  it("met le 1er panneau en 5e position sans changer la disposition", () => {
    expect(panes(five)).toEqual([1, 4, 2, 3, 5]);
    const moved = movePane(five, 1, 4);
    expect(panes(moved)).toEqual([4, 2, 3, 5, 1]);
    // Même forme : on retrouve l'arbre d'origine en remettant l'ordre.
    expect(relabel(moved, [1, 4, 2, 3, 5])).toEqual(five);
  });

  it("ignore un panneau inconnu et borne la position", () => {
    expect(movePane(five, 99, 0)).toBe(five);
    expect(panes(movePane(five, 5, -3))).toEqual([5, 1, 4, 2, 3]);
  });

  it("place une nouvelle fenêtre libre en cascade, dans la zone", () => {
    expect(cascade({ x: 10, y: 10, w: 100, h: 50 }, { width: 500, height: 300 })).toEqual({ x: 38, y: 38, w: 100, h: 50 });
    expect(cascade({ x: 450, y: 10, w: 100, h: 50 }, { width: 500, height: 300 }).x).toBe(28);
  });
});

import { allPanes, arranged, flatten, groupInto, leafOf, showInStack, ungroup } from "../src/layout";

describe("groupes à onglets", () => {
  const base = () => splitPane(splitPane(leaf(1), 1, 2, "row"), 2, 3, "column");

  it("met une fenêtre dans le groupe d'une autre puis le défait", () => {
    let t = groupInto(base(), 1, 3);
    expect(panes(t)).toEqual([3, 2]);
    expect(allPanes(t)).toEqual([1, 3, 2]);
    expect(leafOf(t, 1)?.stack).toEqual([1, 3]);
    t = showInStack(t, 1);
    expect(panes(t)).toEqual([1, 2]);
    t = ungroup(t, 3);
    expect(panes(t)).toEqual([1, 3, 2]);
    expect(leafOf(t, 1)?.stack).toBeUndefined();
  });

  it("retirer un onglet affiche le voisin et dissout un groupe de un", () => {
    let t = groupInto(groupInto(base(), 1, 2), 1, 3);
    expect(leafOf(t, 1)?.stack).toEqual([1, 2, 3]);
    t = removePane(t, 3)!;
    expect(leafOf(t, 1)).toEqual({ type: "leaf", pane: 2, stack: [1, 2] });
    t = removePane(t, 1)!;
    expect(t).toEqual(leaf(2));
  });

  it("échange et déplace les cases avec leur groupe", () => {
    let t = groupInto(base(), 1, 3);
    t = swapPanes(t, 3, 2);
    expect(panes(t)).toEqual([2, 3]);
    expect(leafOf(t, 1)?.stack).toEqual([1, 3]);
    t = movePane(t, 3, 0);
    expect(panes(t)).toEqual([3, 2]);
    expect(allPanes(flatten(t))).toEqual([1, 3, 2]);
  });
});

describe("dispositions", () => {
  const four = () => splitPane(splitPane(splitPane(leaf(1), 1, 2, "column"), 2, 3, "row"), 3, 4, "column");

  it("dwindle garde l'arbre", () => {
    const t = four();
    expect(arranged(t, "dwindle")).toBe(t);
  });

  it("master : une grande à gauche, les autres empilées", () => {
    const t = arranged(four(), "master", 0.6);
    expect(panes(t)).toEqual([1, 2, 3, 4]);
    expect(t.type === "split" && t.dir).toBe("row");
    expect(t.type === "split" && t.ratio).toBe(0.6);
    expect(t.type === "split" && t.b.type === "split" && t.b.dir).toBe("column");
  });

  it("columns : colonnes de tailles égales", () => {
    const t = arranged(four(), "columns");
    expect(panes(t)).toEqual([1, 2, 3, 4]);
    expect(t.type === "split" && t.ratio).toBeCloseTo(0.25);
    expect(arranged(leaf(7), "columns")).toEqual(leaf(7));
  });
});

import { toGrid } from "../src/layout";

describe("arbre → grille", () => {
  it("quatre fenêtres égales dans le coin en haut à droite", () => {
    // gauche | droite ; droite = (2×2) au-dessus d'une horloge
    let t = splitPane(leaf(1), 1, 2, "row");
    t = splitPane(t, 2, 3, "column"); // 2 en haut, 3 en bas
    t = splitPane(t, 2, 4, "row");
    t = splitPane(t, 2, 5, "column");
    t = splitPane(t, 4, 6, "column");
    const g = toGrid(t, (p) => `p${p}`);
    expect(g.grid).toEqual(["p1 p2 p4", "p1 p5 p6", "p1 p3 p3"]);
    expect(g.columns).toEqual([50, 25, 25]);
    expect(g.rows).toEqual([25, 25, 50]);
  });
});

describe("layoutRects", () => {
  it("découpe l'écran selon l'arbre", () => {
    const tree: LayoutNode = { type: "split", dir: "row", ratio: 0.5, a: leaf(1), b: { type: "split", dir: "column", ratio: 0.25, a: { type: "leaf", pane: 2, stack: [2, 3] }, b: leaf(4) } };
    const r = layoutRects(tree);
    expect(r.get(1)).toEqual({ x: 0, y: 0, w: 0.5, h: 1 });
    expect(r.get(2)).toEqual({ x: 0.5, y: 0, w: 0.5, h: 0.25 });
    expect(r.get(4)).toEqual({ x: 0.5, y: 0.25, w: 0.5, h: 0.75 });
    expect(r.has(3)).toBe(false);
  });
});
