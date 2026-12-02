import { describe, expect, it } from "vitest";
import { gridColumns, moveSelection } from "../src/overview";

describe("vue d'ensemble", () => {
  it("choisit le nombre de colonnes", () => {
    expect([1, 2, 3, 4, 5, 9, 10].map(gridColumns)).toEqual([1, 2, 2, 2, 3, 3, 4]);
  });
  it("se déplace dans la grille", () => {
    // 5 cartes (4 espaces + « + ») sur 3 colonnes.
    expect(moveSelection(0, "ArrowRight", 5, 3)).toBe(1);
    expect(moveSelection(4, "ArrowRight", 5, 3)).toBe(4);
    expect(moveSelection(1, "ArrowDown", 5, 3)).toBe(4);
    expect(moveSelection(2, "ArrowDown", 5, 3)).toBe(4);
    expect(moveSelection(4, "ArrowUp", 5, 3)).toBe(1);
    expect(moveSelection(0, "ArrowUp", 5, 3)).toBe(0);
    expect(moveSelection(3, "End", 5, 3)).toBe(4);
  });
});
