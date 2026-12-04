import { describe, expect, it } from "vitest";
import { contrast, readableOn, solidHex, xtermTheme } from "../src/theme";
import type { Theme } from "../src/types";

describe("couleurs du thème", () => {
  it("ramène les trois formats à #rrggbb opaque", () => {
    expect(solidHex("#fff")).toBe("#ffffff");
    expect(solidHex("#1E1E2E")).toBe("#1e1e2e");
    expect(solidHex("#cdd6f400")).toBe("#cdd6f4");
    expect(solidHex("rouge")).toBeNull();
    expect(solidHex("")).toBeNull();
  });

  it("garde un texte lisible sur le fond", () => {
    expect(readableOn("#cdd6f4", "#1e1e2e")).toBe("#cdd6f4");
    // Texte de la couleur du fond : remplacé.
    expect(contrast(readableOn("#1e1e2e", "#1e1e2e"), "#1e1e2e")).toBeGreaterThan(3);
    expect(contrast(readableOn("#ffffff", "#fafafa"), "#fafafa")).toBeGreaterThan(3);
    expect(readableOn(null, "#000000")).toBe("#e6e6ef");
  });

  it("un thème cassé donne quand même un terminal lisible", () => {
    const t = {
      terminal: {
        foreground: "#1e1e2e00", background: "#1e1e2e", cursor: "#1e1e2e", cursor_text: "#1e1e2e", selection: "#585b70",
        black: "#000", red: "#f00", green: "nope", yellow: "#ff0", blue: "#00f", magenta: "#f0f", cyan: "#0ff", white: "#fff",
        bright_black: "#888", bright_red: "#f88", bright_green: "#8f8", bright_yellow: "#ff8", bright_blue: "#88f", bright_magenta: "#f8f", bright_cyan: "#8ff", bright_white: "#fff",
      },
    } as unknown as Theme;
    const x = xtermTheme(t);
    expect(contrast(x.foreground!, "#1e1e2e")).toBeGreaterThan(3);
    expect(contrast(x.cursor!, "#1e1e2e")).toBeGreaterThan(1.8);
    expect(x.background).toBe("#1e1e2e00");
    expect(x.red).toBe("#ff0000");
    expect(x.green).toBeUndefined();
  });
});
