// Mode copie au clavier (façon tmux / vi) : un curseur se promène dans tout
// l'historique du terminal, sans souris.
//
//   ←↓↑→ ou h j k l   déplacer          w b e      mot suivant / précédent / fin
//   0 ^ $             début / texte / fin de ligne
//   g G               tout en haut / tout en bas   H M L      haut / milieu / bas de l'écran
//   Ctrl+U/D, PgPréc/PgSuiv  demi-page / page
//   v                 sélection de caractères      V          sélection de lignes
//   y ou Entrée       copier et sortir             Échap / q  annuler la sélection, puis sortir
//   /                 chercher

export interface Pos {
  x: number;
  y: number;
}

/** Ce que le mode copie doit savoir de l'historique. */
export interface BufferView {
  /** Nombre total de lignes (historique compris). */
  length: number;
  cols: number;
  rows: number;
  viewportY: number;
  line(y: number): string;
}

const isWord = (c: string | undefined) => !!c && /[\p{L}\p{N}_]/u.test(c);
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

/** Nouvelle position après une touche de déplacement (null : pas un déplacement). */
export function move(p: Pos, key: string, b: BufferView, ctrl = false): Pos | null {
  const last = b.length - 1;
  const text = (y: number) => b.line(y).replace(/\s+$/, "");
  const half = Math.max(1, Math.floor(b.rows / 2));
  if (ctrl) {
    if (key === "u") return { x: p.x, y: clamp(p.y - half, 0, last) };
    if (key === "d") return { x: p.x, y: clamp(p.y + half, 0, last) };
    if (key === "b") return { x: p.x, y: clamp(p.y - b.rows, 0, last) };
    if (key === "f") return { x: p.x, y: clamp(p.y + b.rows, 0, last) };
    return null;
  }
  switch (key) {
    case "h":
    case "ArrowLeft":
      return { x: Math.max(0, p.x - 1), y: p.y };
    case "l":
    case "ArrowRight":
      return { x: Math.min(b.cols - 1, p.x + 1), y: p.y };
    case "k":
    case "ArrowUp":
      return { x: p.x, y: Math.max(0, p.y - 1) };
    case "j":
    case "ArrowDown":
      return { x: p.x, y: Math.min(last, p.y + 1) };
    case "PageUp":
      return { x: p.x, y: clamp(p.y - b.rows, 0, last) };
    case "PageDown":
      return { x: p.x, y: clamp(p.y + b.rows, 0, last) };
    case "0":
    case "Home":
      return { x: 0, y: p.y };
    case "^": {
      const t = b.line(p.y);
      const i = t.search(/\S/);
      return { x: i < 0 ? 0 : i, y: p.y };
    }
    case "$":
    case "End":
      return { x: Math.max(0, text(p.y).length - 1), y: p.y };
    case "g":
      return { x: 0, y: 0 };
    case "G":
      return { x: 0, y: last };
    case "H":
      return { x: p.x, y: b.viewportY };
    case "M":
      return { x: p.x, y: clamp(b.viewportY + Math.floor(b.rows / 2), 0, last) };
    case "L":
      return { x: p.x, y: clamp(b.viewportY + b.rows - 1, 0, last) };
    case "w": {
      let { x, y } = p;
      let t = b.line(y);
      while (isWord(t[x])) x++;
      for (;;) {
        while (x < t.length && !isWord(t[x])) x++;
        if (x < text(y).length) return { x, y };
        if (y >= last) return { x: Math.max(0, text(y).length - 1), y };
        y++;
        x = 0;
        t = b.line(y);
      }
    }
    case "e": {
      let { x, y } = p;
      let t = b.line(y);
      x++;
      for (;;) {
        while (x < t.length && !isWord(t[x])) x++;
        if (x < text(y).length) break;
        if (y >= last) return p;
        y++;
        x = 0;
        t = b.line(y);
      }
      while (isWord(t[x + 1])) x++;
      return { x, y };
    }
    case "b": {
      let { x, y } = p;
      let t = b.line(y);
      x--;
      for (;;) {
        while (x >= 0 && !isWord(t[x])) x--;
        if (x >= 0) break;
        if (y === 0) return { x: 0, y: 0 };
        y--;
        t = b.line(y);
        x = t.length - 1;
      }
      while (x > 0 && isWord(t[x - 1])) x--;
      return { x, y };
    }
  }
  return null;
}

/** Début et longueur (en cellules) d'une sélection entre deux positions. */
export function span(a: Pos, b: Pos, cols: number): { x: number; y: number; length: number } {
  const [s, e] = a.y < b.y || (a.y === b.y && a.x <= b.x) ? [a, b] : [b, a];
  return { x: s.x, y: s.y, length: (e.y - s.y) * cols + (e.x - s.x) + 1 };
}
