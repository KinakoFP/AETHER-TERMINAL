import { describe, expect, it } from "vitest";
import { cellNames, freeName, fromWorkspace, gridOf, removeCell, splitCell, toSaved } from "../src/gridedit";
import type { GridNode, WorkspaceDef } from "../src/types";

const ws = (over: Partial<WorkspaceDef>): WorkspaceDef => ({ name: "", arrangement: null, cwd: null, pane: [], grid: [], cells: {}, tree: null, ...over });

describe("éditeur de dispositions", () => {
  it("coupe, retire et nomme les cases", () => {
    let t: GridNode = { type: "cell", name: "c1" };
    t = splitCell(t, "c1", "row", freeName(t));
    t = splitCell(t, "c2", "column", freeName(t));
    expect(cellNames(t)).toEqual(["c1", "c2", "c3"]);
    t = removeCell(t, "c2")!;
    expect(cellNames(t)).toEqual(["c1", "c3"]);
    expect(freeName(t)).toBe("c2");
    expect(removeCell({ type: "cell", name: "x" }, "x")).toBeNull();
  });

  it("l'exemple : aefetch en haut à gauche, 4 en haut à droite, 2 en bas", () => {
    let t: GridNode = { type: "cell", name: "c1" };
    t = splitCell(t, "c1", "column", "c2"); // haut / bas
    t = splitCell(t, "c1", "row", "c3"); // haut : gauche / droite
    t = splitCell(t, "c2", "row", "c4"); // bas : gauche / droite
    t = splitCell(t, "c3", "row", "c5");
    t = splitCell(t, "c3", "column", "c6");
    t = splitCell(t, "c5", "column", "c7");
    const s = toSaved({ tree: t, cells: { c1: { command: "aefetch", cwd: " ", profile: null } } });
    expect(s.grid).toEqual(["c1 c3 c5", "c1 c6 c7", "c2 c4 c4"]);
    expect(s.columns).toEqual([50, 25, 25]);
    expect(s.cells.c1).toEqual({ command: "aefetch", cwd: null, profile: null });
    expect(s.cells.c4).toEqual({ command: null, cwd: null, profile: null });
  });

  it("une liste de fenêtres devient une grille", () => {
    const e = fromWorkspace(ws({ arrangement: "columns", cwd: "~/p", pane: [{ command: "a", cwd: null, profile: null }, { command: "b", cwd: null, profile: "zsh" }] }));
    expect(toSaved(e).grid).toEqual(["c1 c2"]);
    expect(e.cells.c2).toEqual({ command: "b", cwd: "~/p", profile: "zsh" });
    const g = fromWorkspace(ws({ tree: { type: "cell", name: "x" }, cells: { x: { command: "aeclock", cwd: null, profile: null } } }));
    expect(g.cells.x.command).toBe("aeclock");
  });

  it("grilles égales", () => {
    expect(toSaved({ tree: gridOf(2, 2), cells: {} }).grid).toEqual(["c1 c2", "c3 c4"]);
    expect(toSaved({ tree: gridOf(3, 1), cells: {} }).columns.map(Math.round)).toEqual([33, 33, 33]);
  });
});
