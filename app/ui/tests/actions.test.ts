import { describe, expect, it } from "vitest";
import actions from "../../shared/actions.json";
import { ACTION_IDS } from "../src/actions";

describe("actions", () => {
  it("l'interface implémente exactement les actions déclarées", () => {
    expect([...ACTION_IDS].sort()).toEqual(actions.map((a: { id: string }) => a.id).sort());
  });
  it("chaque action a un titre", () => {
    for (const a of actions) expect(a.title.length).toBeGreaterThan(3);
  });
});
