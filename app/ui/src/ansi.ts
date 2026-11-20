// Conversion des séquences de couleur ANSI (SGR) en segments stylés, pour
// afficher dans le Studio l'aperçu exact rendu par le moteur de prompt Rust.

export interface Span {
  text: string;
  fg: string | null;
  bg: string | null;
  bold: boolean;
}

const hex = (r: number, g: number, b: number) => "#" + [r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("");

/** Découpe une ligne en segments. Les séquences autres que SGR sont ignorées. */
export function parseAnsi(input: string): Span[] {
  const spans: Span[] = [];
  let fg: string | null = null;
  let bg: string | null = null;
  let bold = false;
  let text = "";
  const flush = () => {
    if (text) spans.push({ text, fg, bg, bold });
    text = "";
  };
  let i = 0;
  while (i < input.length) {
    const ch = input[i];
    if (ch !== "\x1b") {
      text += ch;
      i++;
      continue;
    }
    const next = input[i + 1];
    if (next === "[") {
      let j = i + 2;
      while (j < input.length && !/[A-Za-z]/.test(input[j])) j++;
      const final = input[j];
      const params = input.slice(i + 2, j);
      i = j + 1;
      if (final !== "m") continue; // déplacements du curseur : sans objet ici
      flush();
      const codes = params === "" ? [0] : params.split(";").map((p) => Number.parseInt(p, 10) || 0);
      for (let k = 0; k < codes.length; k++) {
        const c = codes[k];
        if (c === 0) {
          fg = null;
          bg = null;
          bold = false;
        } else if (c === 1) bold = true;
        else if (c === 22) bold = false;
        else if (c === 39) fg = null;
        else if (c === 49) bg = null;
        else if ((c === 38 || c === 48) && codes[k + 1] === 2) {
          const color = hex(codes[k + 2] ?? 0, codes[k + 3] ?? 0, codes[k + 4] ?? 0);
          if (c === 38) fg = color;
          else bg = color;
          k += 4;
        }
      }
    } else {
      // ESC 7 / ESC 8 (sauvegarde du curseur) et autres : on saute l'octet suivant.
      i += 2;
    }
  }
  flush();
  return spans;
}

/** Retire le texte aligné à droite (entre ESC 7 et ESC 8) : renvoyé à part. */
export function splitRight(line: string): { left: string; right: string } {
  const start = line.indexOf("\x1b7");
  const end = line.indexOf("\x1b8");
  if (start < 0 || end < start) return { left: line, right: "" };
  const inner = line.slice(start + 2, end).replace(/\x1b\[\d+G/, "");
  return { left: line.slice(0, start) + line.slice(end + 2), right: inner };
}
