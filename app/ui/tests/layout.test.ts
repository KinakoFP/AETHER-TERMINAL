import { describe, expect, it } from "vitest";
import { cycle, leaf, moveItem, panes, removePane, splitPane, swapPanes, clampRatio, neighbor } from "../src/layout";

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
