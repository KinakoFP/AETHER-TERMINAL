import { describe, expect, it } from "vitest";
import { move, span, type BufferView } from "../src/copymode";
import { formatDuration, stripPrompt } from "../src/blocks";

const buf = (lines: string[], rows = 2): BufferView => ({ length: lines.length, cols: 20, rows, viewportY: 0, line: (y) => lines[y] ?? "" });

describe("mode copie", () => {
  const b = buf(["foo bar  baz", "", "  qux-quux end"]);
  it("déplacements de base", () => {
    expect(move({ x: 0, y: 0 }, "l", b)).toEqual({ x: 1, y: 0 });
    expect(move({ x: 0, y: 0 }, "h", b)).toEqual({ x: 0, y: 0 });
    expect(move({ x: 3, y: 0 }, "j", b)).toEqual({ x: 3, y: 1 });
    expect(move({ x: 3, y: 0 }, "$", b)).toEqual({ x: 11, y: 0 });
    expect(move({ x: 9, y: 2 }, "^", b)).toEqual({ x: 2, y: 2 });
    expect(move({ x: 4, y: 1 }, "G", b)).toEqual({ x: 0, y: 2 });
    expect(move({ x: 0, y: 2 }, "u", b, true)).toEqual({ x: 0, y: 1 });
    expect(move({ x: 0, y: 0 }, "z", b)).toBeNull();
  });
  it("mots", () => {
    expect(move({ x: 0, y: 0 }, "w", b)).toEqual({ x: 4, y: 0 });
    expect(move({ x: 4, y: 0 }, "w", b)).toEqual({ x: 9, y: 0 });
    expect(move({ x: 9, y: 0 }, "w", b)).toEqual({ x: 2, y: 2 });
    expect(move({ x: 2, y: 2 }, "b", b)).toEqual({ x: 9, y: 0 });
    expect(move({ x: 0, y: 0 }, "e", b)).toEqual({ x: 2, y: 0 });
  });
  it("sélection dans les deux sens", () => {
    expect(span({ x: 2, y: 1 }, { x: 4, y: 1 }, 20)).toEqual({ x: 2, y: 1, length: 3 });
    expect(span({ x: 4, y: 2 }, { x: 2, y: 1 }, 20)).toEqual({ x: 2, y: 1, length: 23 });
  });
});

describe("blocs", () => {
  it("retire le prompt", () => {
    expect(stripPrompt("╰─❯ git status   ")).toBe("git status");
    expect(stripPrompt("user@host:~$ ls -la")).toBe("ls -la");
    expect(stripPrompt("PS C:\\x> dir")).toBe("dir");
    expect(stripPrompt("npm test")).toBe("npm test");
    expect(stripPrompt("❯ ")).toBe("");
  });
  it("durées lisibles", () => {
    expect(formatDuration(12_400)).toBe("12 s");
    expect(formatDuration(125_000)).toBe("2 min 05 s");
    expect(formatDuration(3_900_000)).toBe("1 h 05");
  });
});
