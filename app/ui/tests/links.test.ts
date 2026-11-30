import { describe, expect, it } from "vitest";
import { findLinks } from "../src/links";

const pick = (t: string) => findLinks(t).map((f) => [f.kind, f.target, f.line, f.col, t.slice(f.start, f.end)]);

describe("liens et chemins", () => {
  it("URL sans la ponctuation finale", () => {
    expect(pick("voir https://example.org/a?b=1&c=2, puis.")).toEqual([["url", "https://example.org/a?b=1&c=2", null, null, "https://example.org/a?b=1&c=2"]]);
  });

  it("chemins avec ligne et colonne", () => {
    expect(pick("error: src/app.ts:42:7 boom")).toEqual([["path", "src/app.ts", 42, 7, "src/app.ts:42:7"]]);
    expect(pick("  --> crates/x/src/lib.rs:10")).toEqual([["path", "crates/x/src/lib.rs", 10, null, "crates/x/src/lib.rs:10"]]);
    expect(pick("main.c(12,5): warning")).toEqual([["path", "main.c", 12, 5, "main.c(12,5)"]]);
    expect(pick("C:\\Users\\k\\a.txt.")).toEqual([["path", "C:\\Users\\k\\a.txt", null, null, "C:\\Users\\k\\a.txt"]]);
    expect(pick("cat ~/notes.md ./x/y")).toEqual([
      ["path", "~/notes.md", null, null, "~/notes.md"],
      ["path", "./x/y", null, null, "./x/y"],
    ]);
  });

  it("ignore les nombres, les mots et l'intérieur des URL", () => {
    expect(pick("version 1.5 sur 10.0.0.1 ok")).toEqual([]);
    expect(pick("bonjour le monde")).toEqual([]);
    expect(findLinks("https://x.org/src/app.ts").length).toBe(1);
    expect(pick("README.md")).toEqual([["path", "README.md", null, null, "README.md"]]);
  });
});
