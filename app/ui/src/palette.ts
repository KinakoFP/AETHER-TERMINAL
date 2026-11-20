// Palette de commandes : recherche floue dans les actions, profils et thèmes.

import { fuzzyFilter } from "./fuzzy";
import { h } from "./ui";

export interface PaletteItem {
  label: string;
  group: string;
  hint?: string;
  run: () => void;
}

export class Palette {
  private overlay: HTMLDivElement | null = null;

  get open(): boolean {
    return this.overlay != null;
  }

  show(items: PaletteItem[], placeholder = "Rechercher une commande, un profil, un thème…", initial = ""): void {
    this.close();
    const input = h("input", { class: "palette-input", placeholder, spellcheck: "false", "aria-label": "Recherche" });
    input.value = initial;
    const list = h("div", { class: "palette-list", role: "listbox" });
    const box = h("div", { class: "palette" }, input, list);
    const overlay = h("div", { class: "overlay palette-overlay" }, box);
    this.overlay = overlay;

    let shown: PaletteItem[] = [];
    let index = 0;
    const render = () => {
      shown = fuzzyFilter(input.value, items, (i) => `${i.group} ${i.label}`).slice(0, 60);
      index = Math.min(index, Math.max(0, shown.length - 1));
      list.replaceChildren(
        ...shown.map((it, i) => {
          const row = h(
            "div",
            { class: `palette-row${i === index ? " active" : ""}`, role: "option" },
            h("span", { class: "palette-group" }, it.group),
            h("span", { class: "palette-label" }, it.label),
            it.hint ? h("kbd", {}, it.hint) : null,
          );
          row.onmousemove = () => {
            if (index !== i) {
              index = i;
              render();
            }
          };
          row.onmousedown = (e) => {
            e.preventDefault();
            this.close();
            it.run();
          };
          return row;
        }),
      );
      if (shown.length === 0) list.append(h("div", { class: "palette-empty" }, "Aucun résultat"));
      list.querySelector(".active")?.scrollIntoView({ block: "nearest" });
    };
    input.oninput = () => {
      index = 0;
      render();
    };
    input.onkeydown = (e) => {
      if (e.key === "ArrowDown") index = (index + 1) % Math.max(1, shown.length);
      else if (e.key === "ArrowUp") index = (index - 1 + shown.length) % Math.max(1, shown.length);
      else if (e.key === "Enter") {
        const it = shown[index];
        this.close();
        it?.run();
        e.preventDefault();
        return;
      } else if (e.key === "Escape") {
        this.close();
        e.preventDefault();
        return;
      } else return;
      e.preventDefault();
      render();
    };
    overlay.onmousedown = (e) => {
      if (e.target === overlay) this.close();
    };
    document.body.append(overlay);
    render();
    input.focus();
    input.select();
  }

  close(): void {
    this.overlay?.remove();
    this.overlay = null;
    document.dispatchEvent(new CustomEvent("aether:overlay-closed"));
  }
}
