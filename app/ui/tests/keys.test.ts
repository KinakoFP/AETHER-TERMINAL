import { describe, expect, it } from "vitest";
import { chordsFromEvent, KeyMap, prettyChord } from "../src/keys";

const ev = (key: string, code: string, mods: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {}) => ({
  key,
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...mods,
});

describe("chordsFromEvent", () => {
  it("normalise lettres et modificateurs dans l'ordre canonique", () => {
    expect(chordsFromEvent(ev("T", "KeyT", { ctrlKey: true, shiftKey: true }))).toEqual(["ctrl+shift+t"]);
    expect(chordsFromEvent(ev("d", "KeyD", { altKey: true }))).toEqual(["alt+d"]);
  });

  it("gère les touches nommées", () => {
    expect(chordsFromEvent(ev("Tab", "Tab", { ctrlKey: true }))).toEqual(["ctrl+tab"]);
    expect(chordsFromEvent(ev("ArrowRight", "ArrowRight", { altKey: true }))).toEqual(["alt+right"]);
    expect(chordsFromEvent(ev("F11", "F11"))).toEqual(["f11"]);
    expect(chordsFromEvent(ev(" ", "Space", { ctrlKey: true }))).toEqual(["ctrl+space"]);
  });

  it("ignore un modificateur seul", () => {
    expect(chordsFromEvent(ev("Control", "ControlLeft", { ctrlKey: true }))).toEqual([]);
  });

  it("utilise la touche physique en AZERTY (ctrl+0 → « à »)", () => {
    expect(chordsFromEvent(ev("à", "Digit0", { ctrlKey: true }))).toEqual(["ctrl+à", "ctrl+0"]);
  });

  it("propose « plus » pour la touche +", () => {
    expect(chordsFromEvent(ev("+", "Equal", { ctrlKey: true, shiftKey: true }))).toEqual(["ctrl+shift+plus", "ctrl+shift+="]);
  });
});

describe("KeyMap", () => {
  const km = new KeyMap([
    { keys: "ctrl+shift+t", action: "tab.new" },
    { keys: "ctrl+0", action: "font.reset" },
  ]);
  it("trouve l'action", () => {
    expect(km.match(ev("T", "KeyT", { ctrlKey: true, shiftKey: true }))).toBe("tab.new");
    expect(km.match(ev("à", "Digit0", { ctrlKey: true }))).toBe("font.reset");
    expect(km.match(ev("t", "KeyT", { ctrlKey: true }))).toBeNull();
  });
  it("affiche les raccourcis", () => {
    expect(km.chordFor("tab.new")).toBe("ctrl+shift+t");
    expect(prettyChord("ctrl+shift+t")).toBe("Ctrl+Shift+T");
    expect(prettyChord("ctrl+plus")).toBe("Ctrl++");
  });
});
