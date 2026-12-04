// Application du thème et de l'apparence : variables CSS pour l'interface,
// objet ITheme pour xterm.js.

import type { ITheme } from "@xterm/xterm";
import type { Config, Theme } from "./types";

export function hexToRgb(hex: string): [number, number, number] {
  let h = hex.replace("#", "");
  if (h.length === 3) h = [...h].map((c) => c + c).join("");
  const n = Number.parseInt(h.slice(0, 6), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/**
 * Couleur opaque « #rrggbb » à partir de « #rgb », « #rrggbb » ou « #rrggbbaa »
 * (les trois formats acceptés dans les thèmes). La transparence est retirée :
 * un texte à alpha nul serait invisible. `null` si ce n'est pas une couleur.
 */
export function solidHex(c: string | null | undefined): string | null {
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i.exec((c ?? "").trim());
  if (!m) return null;
  const h = m[1].length === 3 ? [...m[1]].map((x) => x + x).join("") : m[1].slice(0, 6);
  return `#${h.toLowerCase()}`;
}

function luminance(hex: string): number {
  const lin = (v: number) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  const [r, g, b] = hexToRgb(hex);
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

/** Rapport de contraste WCAG entre deux couleurs opaques (1 à 21). */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

/** Contraste minimal du texte du terminal sur son fond. */
export const MIN_TEXT_CONTRAST = 3;

/**
 * `fg` s'il se lit sur `bg`, sinon un texte clair ou foncé selon le fond :
 * un thème ne peut plus rendre le terminal illisible.
 */
export function readableOn(fg: string | null, bg: string, min = MIN_TEXT_CONTRAST): string {
  if (fg && contrast(fg, bg) >= min) return fg;
  return luminance(bg) > 0.4 ? "#1e1e2e" : "#e6e6ef";
}

export function rgba(hex: string, alpha: number): string {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export function xtermTheme(t: Theme): ITheme {
  const c = t.terminal;
  // Couleurs ramenées au format que xterm comprend (#rrggbb) : un code court
  // (#fff) ou une transparence (#rrggbb00) donnait un texte faux ou invisible.
  const bg = solidHex(c.background) ?? "#1e1e2e";
  const fg = readableOn(solidHex(c.foreground), bg);
  const opt = (v: string) => solidHex(v) ?? undefined;
  return {
    foreground: fg,
    // Fond transparent : c'est le panneau qui porte la couleur et l'opacité.
    // On garde la teinte du thème (alpha 0) pour que les calculs de couleur
    // de xterm (texte atténué, contraste) se fassent sur la bonne base.
    background: `${bg}00`,
    // Curseur toujours visible sur le fond, texte dessous lisible sur le curseur.
    cursor: readableOn(solidHex(c.cursor), bg, 1.8),
    cursorAccent: readableOn(solidHex(c.cursor_text), readableOn(solidHex(c.cursor), bg, 1.8)),
    // La sélection peut garder sa transparence : elle passe sous le texte.
    selectionBackground: /^#([0-9a-f]{6}|[0-9a-f]{8})$/i.test(c.selection ?? "") ? c.selection : (opt(c.selection) ?? "#585b7080"),
    black: opt(c.black),
    red: opt(c.red),
    green: opt(c.green),
    yellow: opt(c.yellow),
    blue: opt(c.blue),
    magenta: opt(c.magenta),
    cyan: opt(c.cyan),
    white: opt(c.white),
    brightBlack: opt(c.bright_black),
    brightRed: opt(c.bright_red),
    brightGreen: opt(c.bright_green),
    brightYellow: opt(c.bright_yellow),
    brightBlue: opt(c.bright_blue),
    brightMagenta: opt(c.bright_magenta),
    brightCyan: opt(c.bright_cyan),
    brightWhite: opt(c.bright_white),
  };
}

export const DEFAULT_OPACITY = 0.92;
export const TILING_OPACITY = 0.35;

export const isTiling = (config: Config) => config.appearance.mode === "tiling";

/**
 * Opacité effective (même règle que le backend). Classique : appearance.toml,
 * sinon le thème, sinon 0.92. Bureau en tuiles : appearance.toml, sinon 0.35.
 */
export function effectiveOpacity(config: Config, theme?: Theme): number {
  if (isTiling(config)) return config.appearance.window.opacity ?? TILING_OPACITY;
  return config.appearance.window.opacity ?? theme?.window?.opacity ?? DEFAULT_OPACITY;
}

/** Effet de fond effectif. En bureau en tuiles, jamais Mica (fond opaque). */
export function effectiveEffect(config: Config, theme?: Theme): string {
  const own = config.appearance.window.effect;
  if (isTiling(config)) return own && own !== "mica" ? own : "none";
  return own ?? theme?.window?.effect ?? "mica";
}

/** Style de panneau effectif : en bureau en tuiles, `solid` devient `glass`. */
export function effectiveStyle(config: Config): string {
  const s = config.appearance.window.style ?? "solid";
  return isTiling(config) && s === "solid" ? "glass" : s;
}

export function applyAppearance(config: Config, override?: Theme): Theme {
  const theme = override ?? config.themes[config.appearance.theme] ?? Object.values(config.themes)[0];
  const ui = theme.ui;
  const a = config.appearance;
  const accent = a.accent || ui.accent;
  // appearance.toml d'abord, puis le thème, puis 0.92 (même règle que le backend).
  const tiling = isTiling(config);
  const w = { ...a.window, opacity: effectiveOpacity(config, theme), style: effectiveStyle(config) };
  const root = document.documentElement;
  const vars: Record<string, string> = {
    "--bg": rgba(ui.background, w.opacity),
    "--bg-solid": ui.background,
    "--surface": rgba(ui.surface, Math.min(1, w.opacity + 0.04)),
    "--surface-alt": ui.surface_alt,
    "--border": ui.border,
    "--text": ui.text,
    "--muted": ui.muted,
    "--accent": accent,
    "--accent-soft": rgba(accent, 0.18),
    "--danger": ui.danger,
    "--success": ui.success,
    "--warning": ui.warning,
    "--pane-bg": rgba(theme.terminal.background, w.opacity),
    "--padding": `${w.padding}px`,
    "--radius": `${w.radius}px`,
    "--border-width": `${w.border_width}px`,
    "--gap": `${w.gap}px`,
    "--opacity": String(w.opacity),
    "--inactive-dim": String(w.inactive_dim ?? 0),
    // Fond entre les panneaux : transparent pour les styles « verre », pour
    // laisser voir le fond d'écran dans les espaces.
    "--frame-bg": rgba(ui.background, w.frame_opacity ?? (w.style === "solid" && !tiling ? w.opacity : 0)),
    "--duration": `${config.animations.enabled ? config.animations.duration_ms : 0}ms`,
    "--ui-font": `"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`,
    "--mono-font": a.font.family,
  };
  for (const [k, v] of Object.entries(vars)) root.style.setProperty(k, v);
  root.dataset.variant = theme.variant;
  root.dataset.wstyle = w.style;
  root.dataset.mode = tiling ? "tiling" : "classic";
  root.dataset.focus = w.style === "neon" ? "glow" : (w.focus ?? "accent");
  root.dataset.topbar = config.main.topbar.style ?? "tabs";
  root.classList.toggle("corner-marks", w.style === "brackets" || !!w.corner_marks);
  root.classList.toggle("no-anim", !config.animations.enabled);
  // Effets visuels (appearance.toml › [effects]) ; anciens fichiers : rien.
  root.dataset.crt = config.appearance.effects?.crt ?? "off";
  return theme;
}
