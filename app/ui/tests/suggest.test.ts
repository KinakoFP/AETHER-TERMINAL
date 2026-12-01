import { describe, expect, it } from "vitest";
import { firstWord, suggestFor } from "../src/suggest";

const hist = [
  { command: "git log --oneline", cwd: "/a" },
  { command: "git status --short", cwd: "/b" },
  { command: "git status", cwd: "/a" },
];

describe("suggestions grisées", () => {
  it("la plus récente, de préférence dans le même dossier", () => {
    expect(suggestFor("git st", hist, "/a")).toBe("atus");
    expect(suggestFor("git st", hist, "/z")).toBe("atus --short");
    expect(suggestFor("git", hist, null)).toBe(" log --oneline");
  });
  it("rien pour une ligne vide ou déjà complète", () => {
    expect(suggestFor("  ", hist, null)).toBeNull();
    expect(suggestFor("git status", hist, "/a")).toBe(" --short");
    expect(suggestFor("git log --oneline", hist, null)).toBeNull();
  });
  it("mot suivant", () => {
    expect(firstWord(" --short -v")).toBe(" --short");
    expect(firstWord("atus")).toBe("atus");
  });
});
