// Mode « hints » (façon kitty) : chaque élément intéressant visible à l'écran
// reçoit une ou deux lettres ; les taper copie l'élément (ou l'ouvre, ou
// l'insère dans la ligne de commande) sans toucher la souris.
//
// Fonctions pures : repérage dans le texte et attribution des lettres.

import { findLinks } from "./links";

export type HintKind = "url" | "path" | "hash" | "ip" | "email" | "uuid" | "number";

export interface HintMatch {
  /** Ligne (dans le texte transmis) et index de début / fin (exclu). */
  row: number;
  start: number;
  end: number;
  kind: HintKind;
  text: string;
  /** Chemin sans la ligne/colonne, et celles-ci (chemins uniquement). */
  target: string;
  line: number | null;
  col: number | null;
}

const PATTERNS: [HintKind, RegExp][] = [
  ["email", /\b[\w.+-]+@[\w-]+(?:\.[\w-]+)+\b/g],
  ["uuid", /\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b/gi],
  ["ip", /\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)(?::\d{1,5})?\b/g],
  // Hash git (au moins une lettre et un chiffre, pour éviter les mots et les nombres).
  ["hash", /\b(?=[0-9a-f]*[a-f])(?=[0-9a-f]*\d)[0-9a-f]{7,40}\b/g],
  // Nombres d'au moins 4 chiffres (PID, ports, tailles).
  ["number", /\b\d{4,}\b/g],
];

/** Tout ce qui peut recevoir une lettre, ligne par ligne, sans chevauchement. */
export function findHints(lines: string[]): HintMatch[] {
  const out: HintMatch[] = [];
  lines.forEach((text, row) => {
    const taken: [number, number][] = [];
    const free = (s: number, e: number) => !taken.some(([a, b]) => s < b && e > a);
    const push = (m: Omit<HintMatch, "row">) => {
      if (!free(m.start, m.end)) return;
      taken.push([m.start, m.end]);
      out.push({ row, ...m });
    };
    // Adresses e-mail d'abord : sinon « nom@site.fr » serait pris pour un chemin.
    for (const [kind, re] of PATTERNS.slice(0, 1)) {
      for (const m of text.matchAll(re)) {
        const s = m.index ?? 0;
        push({ start: s, end: s + m[0].length, kind, text: m[0], target: m[0], line: null, col: null });
      }
    }
    for (const f of findLinks(text)) {
      push({ start: f.start, end: f.end, kind: f.kind, text: text.slice(f.start, f.end), target: f.target, line: f.line, col: f.col });
    }
    for (const [kind, re] of PATTERNS.slice(1)) {
      for (const m of text.matchAll(re)) {
        const s = m.index ?? 0;
        push({ start: s, end: s + m[0].length, kind, text: m[0], target: m[0], line: null, col: null });
      }
    }
  });
  // Ordre de lecture : de haut en bas, de gauche à droite.
  return out.sort((a, b) => a.row - b.row || a.start - b.start);
}

/** Lettres faciles à atteindre d'abord (rangée du milieu du clavier AZERTY et QWERTY). */
export const ALPHABET = "fjdkslghrueiwoqpcnvmtybxaz";

/**
 * `n` étiquettes sans préfixe commun : une lettre tant qu'il y a de la place,
 * sinon certaines lettres deviennent des préfixes de deux lettres.
 */
export function labels(n: number, alphabet = ALPHABET): string[] {
  const k = alphabet.length;
  if (n <= k) return [...alphabet.slice(0, n)];
  // p préfixes de deux lettres : (k - p) simples + p * k doubles ≥ n.
  const p = Math.min(k, Math.ceil((n - k) / (k - 1)));
  const singles = [...alphabet.slice(0, k - p)];
  const doubles: string[] = [];
  for (const a of alphabet.slice(k - p)) for (const b of alphabet) doubles.push(a + b);
  return [...singles, ...doubles].slice(0, n);
}

/** Ce que fait une étiquette selon le mode. */
export type HintAction = "copy" | "open" | "insert";

export const HINT_ACTIONS: HintAction[] = ["copy", "insert", "open"];

export const ACTION_LABEL: Record<HintAction, string> = {
  copy: "copier",
  insert: "insérer dans la ligne",
  open: "ouvrir",
};

/** Seuls les liens et les chemins s'ouvrent ; le reste est copié. */
export function canOpen(kind: HintKind): boolean {
  return kind === "url" || kind === "path";
}
