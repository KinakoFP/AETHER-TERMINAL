// Conversion d'un événement clavier en combinaisons normalisées, au même
// format que `aether-config/src/keys.rs` : "ctrl+alt+shift+meta+touche".

export interface KeyLike {
  key: string;
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

const NAMED: Record<string, string> = {
  tab: "tab",
  enter: "enter",
  escape: "escape",
  " ": "space",
  spacebar: "space",
  backspace: "backspace",
  delete: "delete",
  insert: "insert",
  home: "home",
  end: "end",
  pageup: "pageup",
  pagedown: "pagedown",
  arrowup: "up",
  arrowdown: "down",
  arrowleft: "left",
  arrowright: "right",
  "+": "plus",
};

const MODIFIER_KEYS = new Set(["control", "shift", "alt", "altgraph", "meta", "os", "capslock", "numlock"]);

// Touches physiques → caractère US, pour que ctrl+0 fonctionne aussi en
// AZERTY (où la touche 0 produit « à » sans Maj).
const CODE_MAP: Record<string, string> = {
  Equal: "=",
  Minus: "-",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Backquote: "`",
  BracketLeft: "[",
  BracketRight: "]",
  NumpadAdd: "plus",
  NumpadSubtract: "-",
};

function normalizeKeyName(key: string): string | null {
  const lower = key.toLowerCase();
  if (MODIFIER_KEYS.has(lower)) return null;
  if (lower in NAMED) return NAMED[lower];
  if (/^f([1-9]|1[0-9]|2[0-4])$/.test(lower)) return lower;
  if ([...key].length === 1) return lower;
  return null;
}

function keyFromCode(code: string): string | null {
  let m = /^Key([A-Z])$/.exec(code);
  if (m) return m[1].toLowerCase();
  m = /^(?:Digit|Numpad)([0-9])$/.exec(code);
  if (m) return m[1];
  return CODE_MAP[code] ?? null;
}

function prefix(e: KeyLike): string {
  let p = "";
  if (e.ctrlKey) p += "ctrl+";
  if (e.altKey) p += "alt+";
  if (e.shiftKey) p += "shift+";
  if (e.metaKey) p += "meta+";
  return p;
}

/** Combinaisons candidates pour un événement (selon le caractère, puis la touche physique). */
export function chordsFromEvent(e: KeyLike): string[] {
  const out: string[] = [];
  const p = prefix(e);
  const fromKey = normalizeKeyName(e.key);
  if (fromKey) out.push(p + fromKey);
  const fromCode = keyFromCode(e.code);
  if (fromCode && fromCode !== fromKey) out.push(p + fromCode);
  return out;
}

/** Libellé lisible d'une combinaison normalisée : "ctrl+shift+t" → "Ctrl+Shift+T". */
export function prettyChord(chord: string): string {
  return chord
    .split("+")
    .map((part) => {
      if (part === "plus") return "+";
      if (part.length === 1) return part.toUpperCase();
      return part[0].toUpperCase() + part.slice(1);
    })
    .join("+");
}

export class KeyMap {
  private map = new Map<string, string>();

  constructor(bindings: { keys: string; action: string }[] = []) {
    this.set(bindings);
  }

  set(bindings: { keys: string; action: string }[]): void {
    this.map = new Map(bindings.map((b) => [b.keys, b.action]));
  }

  match(e: KeyLike): string | null {
    for (const c of chordsFromEvent(e)) {
      const a = this.map.get(c);
      if (a) return a;
    }
    return null;
  }

  /** Premier raccourci associé à une action (pour l'affichage). */
  chordFor(action: string): string | null {
    for (const [k, a] of this.map) if (a === action) return k;
    return null;
  }
}
