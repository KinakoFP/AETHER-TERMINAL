// Recherche floue pour la palette de commandes (façon Rofi / VS Code).

/** Score d'une correspondance par sous-séquence ; `null` si pas de correspondance. */
export function fuzzyScore(query: string, text: string): number | null {
  const q = fold(query.trim());
  if (!q) return 0;
  const t = fold(text);
  let score = 0;
  let ti = 0;
  let prev = -2;
  for (const ch of q) {
    if (ch === " ") continue;
    const found = t.indexOf(ch, ti);
    if (found < 0) return null;
    // Bonus : caractères consécutifs, début de mot.
    if (found === prev + 1) score += 5;
    if (found === 0 || /[\s.\-_:/(—]/.test(t[found - 1])) score += 8;
    score -= Math.min(found - ti, 10);
    prev = found;
    ti = found + 1;
  }
  if (t.includes(q)) score += 20;
  return score;
}

/** Minuscule et sans accents (« thème » trouvé avec « theme »). */
export function fold(s: string): string {
  return s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

export function fuzzyFilter<T>(query: string, items: T[], text: (item: T) => string): T[] {
  return items
    .map((item, i) => ({ item, i, s: fuzzyScore(query, text(item)) }))
    .filter((x): x is { item: T; i: number; s: number } => x.s !== null)
    .sort((x, y) => y.s - x.s || x.i - y.i)
    .map((x) => x.item);
}
