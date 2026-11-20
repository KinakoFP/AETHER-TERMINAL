import { describe, expect, it } from "vitest";
import { parseAnsi, splitRight } from "../src/ansi";

describe("ansi", () => {
  it("lit couleurs 24 bits, gras et remise à zéro", () => {
    const spans = parseAnsi("\x1b[1m\x1b[38;2;203;166;247m❯ \x1b[0mopen \x1b[48;2;0;0;0m\x1b[38;2;255;255;255m.\x1b[0m");
    expect(spans).toEqual([
      { text: "❯ ", fg: "#cba6f7", bg: null, bold: true },
      { text: "open ", fg: null, bg: null, bold: false },
      { text: ".", fg: "#ffffff", bg: "#000000", bold: false },
    ]);
  });

  it("ignore les déplacements du curseur", () => {
    expect(parseAnsi("a\x1b[36Gb").map((s) => s.text).join("")).toBe("ab");
  });

  it("sépare le texte aligné à droite", () => {
    const { left, right } = splitRight("\x1b7\x1b[60G\x1b[38;2;1;2;3m14:32\x1b[0m\x1b8gauche");
    expect(left).toBe("gauche");
    expect(parseAnsi(right)[0]).toEqual({ text: "14:32", fg: "#010203", bg: null, bold: false });
  });
});

import { slug } from "../src/studio";

describe("slug", () => {
  it("fabrique un identifiant de thème valide", () => {
    expect(slug("Mon Thème Néon !")).toBe("mon-theme-neon");
    expect(slug("   ")).toBe("mon-theme");
  });
});
