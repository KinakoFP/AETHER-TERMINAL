import { describe, expect, it } from "vitest";
import { dominant, hslToHex, rgbToHsl, themeFromImage } from "../src/wallpaper";
import type { Theme } from "../src/types";

/** Image factice : 70 % bleu nuit, 20 % orange, 10 % vert. */
function pixels(): Uint8ClampedArray {
  const out: number[] = [];
  for (let i = 0; i < 1000; i++) {
    const c = i < 700 ? [20, 28, 60] : i < 900 ? [240, 140, 40] : [60, 200, 90];
    out.push(...c, 255);
  }
  return Uint8ClampedArray.from(out);
}

const base = { id: "x", name: "x", variant: "dark", prompt: { style: "twoline", symbol: null, segments: null, transient: null, path_style: null, colors: {} } } as unknown as Theme;

describe("thème depuis une image", () => {
  it("conversions de couleur", () => {
    expect(hslToHex(rgbToHsl([255, 0, 0]))).toBe("#ff0000");
    expect(hslToHex([210, 0.5, 0.5])).toBe("#4080bf");
  });

  it("couleurs dominantes par part", () => {
    const d = dominant(pixels(), 4);
    expect(d[0].share).toBeCloseTo(0.7, 1);
    expect(d[0].rgb.map(Math.round)).toEqual([20, 28, 60]);
  });

  it("fond sombre teinté, accent vif, couleurs valides", () => {
    const t = themeFromImage(pixels(), base);
    expect(t.id).toBe("fond-ecran");
    const [h, , l] = rgbToHsl([1, 3, 5].map((i) => Number.parseInt(t.terminal.background.slice(i, i + 2), 16)) as [number, number, number]);
    expect(l).toBeLessThan(0.15);
    expect(h).toBeGreaterThan(200);
    expect(h).toBeLessThan(250);
    const accentHue = rgbToHsl([1, 3, 5].map((i) => Number.parseInt(t.ui.accent.slice(i, i + 2), 16)) as [number, number, number])[0];
    expect(accentHue).toBeGreaterThan(20);
    expect(accentHue).toBeLessThan(45);
    for (const v of [...Object.values(t.ui), ...Object.values(t.terminal)]) expect(v).toMatch(/^#[0-9a-f]{6}([0-9a-f]{2})?$/);
  });
});
