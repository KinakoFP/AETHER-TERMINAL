// Thème aux couleurs d'une image (façon pywal), calculé dans l'interface à
// partir des pixels d'une miniature : regroupement des couleurs (k-moyennes),
// fond sombre teinté par l'image, accent = la couleur vive la plus présente,
// et les 16 couleurs du terminal prises dans l'image quand elle en a de
// proches, sinon créées dans la même ambiance.

import type { Theme } from "./types";

type Rgb = [number, number, number];
type Hsl = [number, number, number];

export function rgbToHsl([r, g, b]: Rgb): Hsl {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  h *= 60;
  return [h, s, l];
}

export function hslToHex([h, s, l]: Hsl): string {
  s = Math.max(0, Math.min(1, s));
  l = Math.max(0, Math.min(1, l));
  const k = (n: number) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n: number) => l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
  return `#${[f(0), f(8), f(4)].map((v) => Math.round(v * 255).toString(16).padStart(2, "0")).join("")}`;
}

interface Cluster {
  rgb: Rgb;
  share: number;
  hsl: Hsl;
}

/** Couleurs dominantes (k-moyennes sur un échantillon de pixels opaques). */
export function dominant(pixels: ArrayLike<number>, k = 10): Cluster[] {
  const pts: Rgb[] = [];
  const step = Math.max(1, Math.floor(pixels.length / 4 / 6000));
  for (let i = 0; i + 3 < pixels.length; i += 4 * step) {
    if (pixels[i + 3] < 128) continue;
    pts.push([pixels[i], pixels[i + 1], pixels[i + 2]]);
  }
  if (!pts.length) return [{ rgb: [30, 30, 40], share: 1, hsl: rgbToHsl([30, 30, 40]) }];
  // Départ : points répartis selon la luminosité (résultat stable, sans hasard).
  const sorted = [...pts].sort((a, b) => a[0] + a[1] + a[2] - (b[0] + b[1] + b[2]));
  const n = Math.min(k, pts.length);
  let centers: Rgb[] = Array.from({ length: n }, (_, i) => [...sorted[Math.floor(((i + 0.5) * sorted.length) / n)]] as Rgb);
  let counts = new Array(n).fill(0);
  for (let iter = 0; iter < 12; iter++) {
    const sums = centers.map(() => [0, 0, 0]);
    counts = new Array(n).fill(0);
    for (const p of pts) {
      let best = 0;
      let bd = Infinity;
      for (let c = 0; c < n; c++) {
        const d = (p[0] - centers[c][0]) ** 2 + (p[1] - centers[c][1]) ** 2 + (p[2] - centers[c][2]) ** 2;
        if (d < bd) {
          bd = d;
          best = c;
        }
      }
      sums[best][0] += p[0];
      sums[best][1] += p[1];
      sums[best][2] += p[2];
      counts[best]++;
    }
    centers = centers.map((c, i) => (counts[i] ? (sums[i].map((v) => v / counts[i]) as Rgb) : c));
  }
  return centers
    .map((rgb, i) => ({ rgb, share: counts[i] / pts.length, hsl: rgbToHsl(rgb) }))
    .filter((c) => c.share > 0)
    .sort((a, b) => b.share - a.share);
}

const hueDist = (a: number, b: number) => {
  const d = Math.abs(a - b) % 360;
  return d > 180 ? 360 - d : d;
};

/** Thème « Fond d'écran » : couleurs tirées des pixels, le reste repris de `base`. */
export function themeFromImage(pixels: ArrayLike<number>, base: Theme): Theme {
  const cl = dominant(pixels);
  // Teinte d'ambiance : la couleur la plus présente qui a un peu de saturation.
  const mood = cl.find((c) => c.hsl[1] > 0.12) ?? cl[0];
  const moodHue = mood.hsl[0];
  const moodSat = Math.min(0.35, mood.hsl[1]);
  const avgSat = cl.reduce((s, c) => s + c.hsl[1] * c.share, 0);

  const bg = hslToHex([moodHue, moodSat * 0.6, 0.1]);
  const fg = hslToHex([moodHue, Math.min(0.25, moodSat), 0.88]);
  // Accent : couleur vive et présente, ramenée à une clarté lisible sur fond sombre.
  const vivid = [...cl].sort((a, b) => b.hsl[1] * Math.sqrt(b.share) * (1 - Math.abs(b.hsl[2] - 0.55)) - a.hsl[1] * Math.sqrt(a.share) * (1 - Math.abs(a.hsl[2] - 0.55)))[0];
  const accentHsl: Hsl = [vivid.hsl[0], Math.max(0.55, vivid.hsl[1]), 0.68];
  const accent = hslToHex(accentHsl);

  const sat = Math.max(0.45, Math.min(0.75, avgSat + 0.3));
  const pick = (hue: number): Hsl => {
    const near = cl.filter((c) => c.hsl[1] > 0.25 && hueDist(c.hsl[0], hue) < 28).sort((a, b) => b.share - a.share)[0];
    return [near ? near.hsl[0] : hue, near ? Math.max(0.45, near.hsl[1]) : sat, 0.66];
  };
  const hues = { red: 355, green: 125, yellow: 45, blue: 215, magenta: 300, cyan: 185 };
  const normal: Record<string, string> = {};
  const bright: Record<string, string> = {};
  for (const [name, hue] of Object.entries(hues)) {
    const [h, s, l] = pick(hue);
    normal[name] = hslToHex([h, s, l]);
    bright[name] = hslToHex([h, Math.min(1, s + 0.08), l + 0.1]);
  }
  const shade = (l: number, s = moodSat * 0.6) => hslToHex([moodHue, s, l]);

  return {
    ...base,
    id: "fond-ecran",
    name: "Fond d'écran",
    variant: "dark",
    builtin: false,
    ui: {
      background: bg,
      surface: shade(0.14),
      surface_alt: shade(0.18),
      border: shade(0.26),
      text: fg,
      muted: shade(0.58, Math.min(0.2, moodSat)),
      accent,
      danger: normal.red,
      success: normal.green,
      warning: normal.yellow,
    },
    terminal: {
      foreground: fg,
      background: bg,
      cursor: accent,
      cursor_text: bg,
      selection: `${accent}55`,
      black: shade(0.2),
      red: normal.red,
      green: normal.green,
      yellow: normal.yellow,
      blue: normal.blue,
      magenta: normal.magenta,
      cyan: normal.cyan,
      white: shade(0.78, Math.min(0.15, moodSat)),
      bright_black: shade(0.42),
      bright_red: bright.red,
      bright_green: bright.green,
      bright_yellow: bright.yellow,
      bright_blue: bright.blue,
      bright_magenta: bright.magenta,
      bright_cyan: bright.cyan,
      bright_white: hslToHex([moodHue, Math.min(0.2, moodSat), 0.95]),
    },
    // Couleurs de saisie et du prompt : recalculées depuis la nouvelle palette.
    syntax: { command: null, argument: null, flag: null, string: null, unknown: null, variable: null, comment: null, operator: null, number: null },
    prompt: {
      ...base.prompt,
      colors: { user: null, host: null, path: null, git: null, time: null, shell: null, symbol: null, symbol_error: null, connector: null, segment_text: null },
    },
    window: { opacity: null, effect: null },
  };
}
