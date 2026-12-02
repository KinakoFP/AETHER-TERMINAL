// Traînée du curseur (façon Neovide) : quand le curseur saute d'un endroit à
// l'autre, une forme étirée relie l'ancienne case à la nouvelle et s'efface.
// Fonctions de géométrie pures, testées à part.

export interface Pt {
  x: number;
  y: number;
}

/** Enveloppe convexe (chaîne monotone), dans le sens trigonométrique. */
export function convexHull(points: Pt[]): Pt[] {
  const p = [...points].sort((a, b) => a.x - b.x || a.y - b.y);
  if (p.length <= 2) return p;
  const cross = (o: Pt, a: Pt, b: Pt) => (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
  const lower: Pt[] = [];
  for (const q of p) {
    while (lower.length >= 2 && cross(lower[lower.length - 2], lower[lower.length - 1], q) <= 0) lower.pop();
    lower.push(q);
  }
  const upper: Pt[] = [];
  for (const q of [...p].reverse()) {
    while (upper.length >= 2 && cross(upper[upper.length - 2], upper[upper.length - 1], q) <= 0) upper.pop();
    upper.push(q);
  }
  return [...lower.slice(0, -1), ...upper.slice(0, -1)];
}

export const corners = (x: number, y: number, w: number, h: number): Pt[] => [
  { x, y },
  { x: x + w, y },
  { x: x + w, y: y + h },
  { x, y: y + h },
];

/** Courbes de la tête (rapide) et de la queue (en retard) entre 0 et 1. */
export function trailProgress(t: number): { head: number; tail: number; alpha: number } {
  const c = Math.min(1, Math.max(0, t));
  const head = 1 - (1 - c) ** 3;
  const tail = c * c;
  return { head, tail, alpha: 1 - c };
}

/** Saut assez grand pour mériter une traînée (la frappe normale n'en laisse pas). */
export function isJump(from: Pt, to: Pt): boolean {
  return Math.abs(to.y - from.y) >= 1 || Math.abs(to.x - from.x) >= 3;
}
