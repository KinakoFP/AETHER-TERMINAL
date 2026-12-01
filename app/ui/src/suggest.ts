// Suggestions grisées dessinées par Aether, pour les shells qui n'en ont pas
// (Bash). Le shell marque la fin de son prompt (OSC 133;B) : tout ce qui est
// tapé ensuite est la commande ; on y propose la fin de la commande la plus
// récente qui commence pareil (d'abord dans le même dossier), et → l'accepte.
//
// PowerShell (PSReadLine), Zsh et Fish affichent leurs propres suggestions et
// n'envoient pas cette marque : rien n'est dessiné en double.

import * as ipc from "./ipc";

export interface HistoryItem {
  command: string;
  cwd: string;
}

/** Fin de la commande à proposer, ou null. */
export function suggestFor(typed: string, history: readonly HistoryItem[], cwd: string | null): string | null {
  if (!typed.trim() || typed.length > 400) return null;
  let any: string | null = null;
  for (const h of history) {
    if (h.command.length <= typed.length || !h.command.startsWith(typed)) continue;
    if (cwd && h.cwd === cwd) return h.command.slice(typed.length);
    any ??= h.command.slice(typed.length);
  }
  return any;
}

/** Premier mot de la suggestion (avec l'espace qui le précède) : Ctrl+→ ou Alt+F. */
export function firstWord(rest: string): string {
  const m = /^\s*\S+/.exec(rest);
  return m ? m[0] : rest;
}

/**
 * Historique partagé par toutes les fenêtres : celui d'aehist (rechargé de
 * temps en temps) plus les commandes tapées depuis l'ouverture d'Aether.
 */
class SharedHistory {
  private loaded: HistoryItem[] = [];
  private session: HistoryItem[] = [];
  private loadedAt = 0;
  private loading: Promise<void> | null = null;

  get items(): HistoryItem[] {
    return [...this.session, ...this.loaded];
  }

  /** Recharge data/history.tsv au plus toutes les 20 s. */
  refresh(): void {
    if (this.loading || Date.now() - this.loadedAt < 20_000) return;
    this.loading = ipc
      .historyCommands()
      .then((h) => {
        this.loaded = h;
        this.loadedAt = Date.now();
      })
      .catch(() => {
        this.loadedAt = Date.now();
      })
      .finally(() => (this.loading = null));
  }

  add(command: string, cwd: string | null): void {
    const c = command.trim();
    if (!c || c.includes("\n") || command.startsWith(" ")) return;
    this.session = [{ command: c, cwd: cwd ?? "" }, ...this.session.filter((h) => h.command !== c || h.cwd !== (cwd ?? ""))].slice(0, 500);
  }
}

export const sharedHistory = new SharedHistory();
