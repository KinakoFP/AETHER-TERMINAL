// Barre de recherche dans la sortie du panneau actif (addon search de xterm).

import type { TerminalPane } from "./pane";
import { h } from "./ui";

export class SearchBar {
  private el: HTMLDivElement | null = null;
  private pane: TerminalPane | null = null;

  get open(): boolean {
    return this.el != null;
  }

  toggle(pane: TerminalPane, accent: string): void {
    if (this.el && this.pane === pane) {
      this.close();
      return;
    }
    this.close();
    this.pane = pane;
    const input = h("input", { class: "search-input", placeholder: "Rechercher…", spellcheck: "false", "aria-label": "Rechercher dans la sortie" });
    const count = h("span", { class: "search-count" });
    const caseBtn = h("button", { class: "icon-btn", title: "Respecter la casse", "aria-pressed": "false" }, "Aa");
    const regexBtn = h("button", { class: "icon-btn", title: "Expression régulière", "aria-pressed": "false" }, ".*");
    const prev = h("button", { class: "icon-btn", title: "Précédent (Maj+Entrée)" }, "↑");
    const next = h("button", { class: "icon-btn", title: "Suivant (Entrée)" }, "↓");
    const close = h("button", { class: "icon-btn", title: "Fermer (Échap)" }, "✕");
    this.el = h("div", { class: "searchbar" }, input, count, caseBtn, regexBtn, prev, next, close);
    pane.el.append(this.el);

    const opts = () => ({
      caseSensitive: caseBtn.getAttribute("aria-pressed") === "true",
      regex: regexBtn.getAttribute("aria-pressed") === "true",
      decorations: {
        matchBackground: "#00000000",
        matchBorder: accent,
        matchOverviewRuler: accent,
        activeMatchBackground: accent,
        activeMatchColorOverviewRuler: accent,
      },
    });
    const sub = pane.search.onDidChangeResults((r) => {
      count.textContent = input.value ? (r.resultCount ? `${r.resultIndex + 1}/${r.resultCount}` : "0") : "";
    });
    const find = (dir: 1 | -1, incremental = false) => {
      if (!input.value) {
        pane.search.clearDecorations();
        count.textContent = "";
        return;
      }
      try {
        if (dir === 1) pane.search.findNext(input.value, { ...opts(), incremental });
        else pane.search.findPrevious(input.value, opts());
      } catch {
        count.textContent = "regex invalide";
      }
    };
    const toggleBtn = (b: HTMLButtonElement) => {
      b.setAttribute("aria-pressed", b.getAttribute("aria-pressed") === "true" ? "false" : "true");
      find(1, true);
    };
    input.oninput = () => find(1, true);
    input.onkeydown = (e) => {
      if (e.key === "Enter") find(e.shiftKey ? -1 : 1);
      else if (e.key === "Escape") this.close();
      else return;
      e.preventDefault();
    };
    caseBtn.onclick = () => toggleBtn(caseBtn);
    regexBtn.onclick = () => toggleBtn(regexBtn);
    prev.onclick = () => find(-1);
    next.onclick = () => find(1);
    close.onclick = () => this.close();
    (this.el as HTMLDivElement & { _sub?: { dispose(): void } })._sub = sub;
    const sel = pane.term.getSelection();
    if (sel && !sel.includes("\n")) {
      input.value = sel;
      find(1, true);
    }
    input.focus();
    input.select();
  }

  close(): void {
    if (!this.el) return;
    (this.el as HTMLDivElement & { _sub?: { dispose(): void } })._sub?.dispose();
    this.el.remove();
    this.el = null;
    this.pane?.search.clearDecorations();
    this.pane?.focus();
    this.pane = null;
  }
}
