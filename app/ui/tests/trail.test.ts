import { describe, expect, it } from "vitest";
import { convexHull, corners, isJump, trailProgress } from "../src/trail";

describe("traînée du curseur", () => {
  it("relie deux cases par leur enveloppe", () => {
    const hull = convexHull([...corners(0, 0, 1, 2), ...corners(5, 4, 1, 2)]);
    expect(hull).toHaveLength(6);
    expect(hull).toContainEqual({ x: 0, y: 0 });
    expect(hull).toContainEqual({ x: 6, y: 6 });
    expect(hull).not.toContainEqual({ x: 1, y: 2 });
  });
  it("la tête part vite, la queue suit", () => {
    const m = trailProgress(0.5);
    expect(m.head).toBeGreaterThan(m.tail);
    expect(trailProgress(1)).toEqual({ head: 1, tail: 1, alpha: 0 });
  });
  it("ignore la frappe", () => {
    expect(isJump({ x: 3, y: 1 }, { x: 4, y: 1 })).toBe(false);
    expect(isJump({ x: 3, y: 1 }, { x: 0, y: 2 })).toBe(true);
  });
});
