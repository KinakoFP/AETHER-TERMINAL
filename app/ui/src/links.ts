// Repérage des liens et des chemins dans une ligne du terminal (fonctions pures).
//
// - URL http(s) : ouvertes dans le navigateur ;
// - chemins de fichiers, avec ligne et colonne facultatives :
//     src/app.ts:42   src/app.ts:42:7   ./x.rs   ~/notes.md   C:\x\y.txt
//     main.c(12,5)    (MSVC)            /etc/hosts
//   Ils ne sont soulignés que s'ils existent (vérifié par le backend).

export interface Found {
  /** Index de début et de fin (exclu) dans le texte. */
  start: number;
  end: number;
  kind: "url" | "path";
  /** URL, ou chemin sans la ligne/colonne. */
  target: string;
  line: number | null;
  col: number | null;
}

const URL_RE = /\bhttps?:\/\/[^\s<>"'`]*[^\s<>"'`.,;:!?)\]}]/g;

// Préfixe (lecteur, ~, ./, ../, /), dossiers, nom, puis :ligne:col ou (ligne,col).
const PATH_RE = /(?:[A-Za-z]:[\\/]|~[\\/]|\.{1,2}[\\/]|[\\/])?(?:[\w.@+-]+[\\/])*[\w@+-][\w.@+-]*(?::(\d+)(?::(\d+))?|\((\d+)(?:,\s?(\d+))?\))?/g;

/** Ressemble à un chemin : contient un séparateur, ou se termine par une extension. */
function pathLike(p: string): boolean {
  if (/^\d+(\.\d+)*$/.test(p)) return false; // 1.5, 10.0.0.1
  if (/[\\/]/.test(p)) return p.replace(/[\\/.~]/g, "").length > 0;
  return /^[\w@+-][\w.@+-]*\.[A-Za-z][A-Za-z0-9]{0,7}$/.test(p);
}

export function findLinks(text: string): Found[] {
  const out: Found[] = [];
  const taken: [number, number][] = [];
  for (const m of text.matchAll(URL_RE)) {
    const start = m.index ?? 0;
    out.push({ start, end: start + m[0].length, kind: "url", target: m[0], line: null, col: null });
    taken.push([start, start + m[0].length]);
  }
  for (const m of text.matchAll(PATH_RE)) {
    const start = m.index ?? 0;
    const end = start + m[0].length;
    if (taken.some(([a, b]) => start < b && end > a)) continue;
    // Pas au milieu d'un mot (ex. « abc:def/x » d'une URL d'un autre schéma).
    if (start > 0 && /[\w:/\\]/.test(text[start - 1]) && !/[A-Za-z]:/.test(m[0].slice(0, 2))) continue;
    const lineStr = m[1] ?? m[3];
    const colStr = m[2] ?? m[4];
    let target = m[0];
    const cut = target.search(/:\d+(:\d+)?$|\(\d+(,\s?\d+)?\)$/);
    if (cut > 0) target = target.slice(0, cut);
    // Ponctuation de fin de phrase.
    const trimmed = target.replace(/[.,;:]+$/, "");
    if (!pathLike(trimmed)) continue;
    const realEnd = cut > 0 ? end : start + trimmed.length;
    out.push({
      start,
      end: realEnd,
      kind: "path",
      target: trimmed,
      line: lineStr ? Number(lineStr) : null,
      col: colStr ? Number(colStr) : null,
    });
  }
  return out.sort((a, b) => a.start - b.start);
}
