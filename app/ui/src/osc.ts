// Analyse des séquences OSC d'intégration shell (fonctions pures).
//
// - OSC 7 ; file://hôte/chemin       répertoire courant (convention Unix)
// - OSC 9 ; 9 ; "C:\chemin"          répertoire courant (convention Windows Terminal)
// - OSC 133 ; D ; code               fin de commande et code de sortie (FinalTerm)
// - OSC 133 ; B                      fin du prompt : la saisie commence (Bash, pour les suggestions)
//
// Les shells ne les émettent pas tous par défaut : voir scripts/shell-integration/.

export function parseOsc7(data: string): string | null {
  if (!data.startsWith("file://")) return null;
  const rest = data.slice("file://".length);
  const slash = rest.indexOf("/");
  if (slash < 0) return null;
  let path: string;
  try {
    path = decodeURIComponent(rest.slice(slash));
  } catch {
    return null;
  }
  // file:///C:/Users/x → C:/Users/x
  if (/^\/[A-Za-z]:/.test(path)) path = path.slice(1);
  return path || null;
}

export function parseOsc9(data: string): string | null {
  if (!data.startsWith("9;")) return null;
  let p = data.slice(2);
  if (p.startsWith('"') && p.endsWith('"') && p.length >= 2) p = p.slice(1, -1);
  return p || null;
}

export type Osc133 = { kind: "end"; code: number | null } | { kind: "input" };

export function parseOsc133(data: string): Osc133 | null {
  const parts = data.split(";");
  if (parts[0] === "B") return { kind: "input" };
  if (parts[0] !== "D") return null;
  if (parts.length < 2 || parts[1] === "") return { kind: "end", code: null };
  const n = Number.parseInt(parts[1], 10);
  return { kind: "end", code: Number.isFinite(n) ? n : null };
}
