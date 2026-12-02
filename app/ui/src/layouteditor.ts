// Éditeur visuel des dispositions (panneau Apparence › Dispositions).
//
// À gauche la liste des dispositions (nouvelle, dupliquer, supprimer) ; au
// centre le plan de l'espace : on choisit une case, on la coupe en deux, on
// tire les séparateurs ; en dessous, ce qui tourne dans la case (commande,
// dossier, profil). Les changements restent des brouillons jusqu'à
// « Enregistrer », qui écrit layouts.toml (et main.toml pour le démarrage).

import {
  cellNames,
  cloneSpace,
  emptyCell,
  freeName,
  fromWorkspace,
  gridOf,
  removeCell,
  slug,
  splitCell,
  toSaved,
  type EditSpace,
} from "./gridedit";
import * as ipc from "./ipc";
import type { CellDef, Config, GridNode, LayoutDef, Profile } from "./types";
import { h } from "./ui";

export interface LayoutEditorHost {
  config(): Config;
  profiles(): Profile[];
  /** Ouvre la disposition telle qu'elle est dans l'éditeur, dans de nouveaux espaces. */
  tryLayout(def: LayoutDef): void;
  setStartupLayout(id: string): Promise<void>;
  confirm(title: string, body: string, label: string): Promise<boolean>;
  notice(text: string, kind?: "info" | "error" | "success"): void;
}

interface Draft {
  /** Identifiant dans layouts.toml (null : pas encore enregistrée). */
  origId: string | null;
  name: string;
  spaces: EditSpace[];
  startup: boolean;
  dirty: boolean;
}

const SUGGESTIONS: [string, string][] = [
  ["aefetch", "fiche système"],
  ["aematrix", "pluie Matrix"],
  ["aematrix --color cyan", "Matrix cyan"],
  ["aeclock", "horloge"],
  ["aefire", "feu"],
  ["aerain --orage", "pluie et orage"],
  ["aelava", "lampe à lave"],
  ["aestars --cpu", "étoiles (CPU)"],
  ["aemoon", "phase de la lune"],
  ["aedonut", "donut 3D"],
  ["aelife --graine git", "jeu de la vie"],
  ["aecity", "ville selon l'heure"],
  ["aeaquarium --git", "aquarium"],
  ["aecava", "visualiseur audio"],
  ["aepipes", "tuyaux"],
  ["aeforest --nuit", "forêt de nuit"],
  ["aebonsai", "bonsaï"],
  ["aeaurora", "aurore boréale"],
  ["aeocean", "sous la mer"],
  ["aesand --minutes 5", "sablier 5 min"],
  ["aesynth", "route synthwave"],
  ["aetrain", "train"],
  ["aerainwin", "vitre sous la pluie"],
  ["aeneon", "enseigne néon"],
  ["aeblackhole", "trou noir"],
  ["aegalaxy", "galaxie"],
  ["aefluid", "encre dans l'eau"],
  ["aecrystal --givre", "givre"],
  ["aesys", "moniteur"],
  ["aeproc", "processus"],
  ["aegit", "git"],
  ["aefm", "fichiers"],
  ["aehist stats", "historique"],
  ["aenote", "notes"],
  ["aelog app.log", "journal"],
  ["aedocker", "conteneurs"],
  ["aeport", "ports"],
  ["aemeteo --watch", "météo"],
  ["aemusic", "musique"],
  ["aedisk", "disque"],
];

export class LayoutEditor {
  private drafts = new Map<string, Draft>();
  private selected: string | null = null;
  private space = 0;
  private cell: string | null = null;
  private newCount = 0;
  private root: HTMLElement | null = null;
  private busy = false;

  constructor(private host: LayoutEditorHost) {}

  /** Clé d'une disposition de la configuration. */
  private static key(id: string): string {
    return `id:${id}`;
  }

  private layouts(): LayoutDef[] {
    return this.host.config().layouts;
  }

  /** Brouillon de la disposition choisie (créé depuis la configuration au besoin). */
  private draft(key: string | null): Draft | null {
    if (!key) return null;
    const known = this.drafts.get(key);
    if (known) return known;
    const def = this.layouts().find((l) => LayoutEditor.key(l.id) === key);
    if (!def) return null;
    const d: Draft = {
      origId: def.id,
      name: def.name || def.id,
      spaces: (def.workspace.length ? def.workspace : [def]).map(fromWorkspace),
      startup: this.host.config().main.startup.layout === def.id,
      dirty: false,
    };
    this.drafts.set(key, d);
    return d;
  }

  /** Ouvre l'éditeur sur une disposition précise. */
  select(id: string): void {
    this.selected = LayoutEditor.key(id);
    this.space = 0;
    this.cell = null;
  }

  render(into: HTMLElement): void {
    this.root = into;
    // La configuration a pu changer (enregistrement) : les brouillons propres se resynchronisent.
    for (const [k, d] of this.drafts) if (!d.dirty && d.origId) this.drafts.delete(k);
    const items: [string, string, Draft | null][] = [
      ...this.layouts().map((l) => [LayoutEditor.key(l.id), l.name || l.id, this.drafts.get(LayoutEditor.key(l.id)) ?? null] as [string, string, Draft | null]),
      ...[...this.drafts].filter(([, d]) => !d.origId).map(([k, d]) => [k, d.name, d] as [string, string, Draft | null]),
    ];
    if (!this.selected || !items.some(([k]) => k === this.selected)) this.selected = items[0]?.[0] ?? null;
    const d = this.draft(this.selected);
    if (d) this.space = Math.min(this.space, d.spaces.length - 1);
    const sp = d?.spaces[this.space];
    if (sp && (!this.cell || !(this.cell in sp.cells) || !cellNames(sp.tree).includes(this.cell))) this.cell = cellNames(sp.tree)[0];
    const startupId = this.host.config().main.startup.layout;

    // ------------------------------------------------------------- liste
    const list = h(
      "div",
      { class: "le-items", role: "listbox", "aria-label": "Dispositions" },
      ...items.map(([k, name, dr]) => {
        const def = this.layouts().find((l) => LayoutEditor.key(l.id) === k);
        const count = dr ? dr.spaces.reduce((n, s) => n + cellNames(s.tree).length, 0) : def ? this.countDef(def) : 0;
        const b = h(
          "button",
          { type: "button", class: `le-item${k === this.selected ? " on" : ""}`, role: "option", "aria-selected": String(k === this.selected) },
          h("strong", {}, `${name}${dr?.dirty ? " •" : ""}`),
          h("span", { class: "le-meta" }, `${count} fenêtre${count > 1 ? "s" : ""}${def && def.id === startupId ? " · au démarrage" : ""}`),
        );
        b.onclick = () => {
          this.selected = k;
          this.space = 0;
          this.cell = null;
          this.rerender();
        };
        return b;
      }),
    );
    const btn = (label: string, run: () => void, cls = "lk-btn", disabled = false) => {
      const b = h("button", { type: "button", class: cls }, label);
      b.disabled = disabled;
      b.onclick = run;
      return b;
    };
    const aside = h(
      "aside",
      { class: "le-list" },
      h("h3", { class: "lk-h" }, "Dispositions"),
      list,
      h(
        "div",
        { class: "le-list-actions" },
        btn("+ Nouvelle", () => this.create(), "lk-btn accent"),
        btn("Dupliquer", () => this.duplicate(), "lk-btn", !d),
        btn("Supprimer", () => void this.remove(), "lk-btn", !d),
      ),
    );
    if (!d || !sp) {
      into.replaceChildren(h("div", { class: "le" }, aside, h("section", { class: "le-main le-empty" }, h("p", {}, "Aucune disposition. « + Nouvelle » pour en dessiner une."))));
      return;
    }

    // ------------------------------------------------------- en-tête
    const nameInput = h("input", { type: "text", class: "le-name", value: d.name, "aria-label": "Nom de la disposition", maxlength: "60" });
    nameInput.oninput = () => {
      d.name = nameInput.value;
      this.touch(d);
    };
    const startBtn = btn(d.startup ? "Au lancement d'Aether : oui" : "Au lancement d'Aether : non", () => {
      d.startup = !d.startup;
      this.touch(d);
      this.rerender();
    }, `lk-chip wide${d.startup ? " on" : ""}`);
    const spaces = h(
      "div",
      { class: "le-spaces", role: "tablist" },
      ...d.spaces.map((_, i) => {
        const t = h("button", { type: "button", class: `le-space${i === this.space ? " on" : ""}`, role: "tab" }, `Espace ${i + 1}`);
        t.onclick = () => {
          this.space = i;
          this.cell = null;
          this.rerender();
        };
        return t;
      }),
      btn("+ espace", () => {
        if (d.spaces.length >= 9) return this.host.notice("9 espaces au plus.", "info");
        d.spaces.push({ tree: { type: "cell", name: "c1" }, cells: { c1: emptyCell() } });
        this.space = d.spaces.length - 1;
        this.cell = "c1";
        this.touch(d);
        this.rerender();
      }, "le-space add"),
      d.spaces.length > 1
        ? btn("Retirer cet espace", () => {
            d.spaces.splice(this.space, 1);
            this.space = Math.max(0, this.space - 1);
            this.cell = null;
            this.touch(d);
            this.rerender();
          }, "le-space remove")
        : null,
    );

    // ------------------------------------------------------------ plan
    const canvas = h("div", { class: "le-canvas", "aria-label": "Plan de l'espace" }, this.buildNode(sp.tree, sp, d));

    // ------------------------------------------------------ outils case
    const total = cellNames(sp.tree).length;
    const cut = (dir: "row" | "column") => {
      if (!this.cell) return;
      if (total >= 16) return this.host.notice("16 fenêtres au plus par espace.", "info");
      const nn = freeName(sp.tree);
      sp.tree = splitCell(sp.tree, this.cell, dir, nn);
      sp.cells[nn] = emptyCell();
      this.cell = nn;
      this.touch(d);
      this.rerender();
    };
    const tools = h(
      "div",
      { class: "le-tools" },
      btn("⇆ Couper à droite", () => cut("row")),
      btn("⇅ Couper en dessous", () => cut("column")),
      btn("Supprimer la case", () => {
        if (!this.cell || total < 2) return this.host.notice("Un espace garde au moins une fenêtre.", "info");
        const t = removeCell(sp.tree, this.cell);
        if (t) {
          delete sp.cells[this.cell];
          sp.tree = t;
          this.cell = null;
          this.touch(d);
          this.rerender();
        }
      }, "lk-btn", total < 2),
      h("span", { class: "le-sep" }),
      h("span", { class: "lk-label" }, "Grille"),
      ...[
        [1, 1],
        [2, 1],
        [1, 2],
        [2, 2],
        [3, 2],
        [3, 3],
      ].map(([c, r]) =>
        btn(`${c}×${r}`, () => {
          const tree = gridOf(c, r);
          const cells: Record<string, CellDef> = {};
          // Les commandes déjà choisies sont gardées, dans l'ordre.
          const old = cellNames(sp.tree).map((n) => sp.cells[n] ?? emptyCell());
          cellNames(tree).forEach((n, i) => (cells[n] = old[i] ? { ...old[i] } : emptyCell()));
          sp.tree = tree;
          sp.cells = cells;
          this.cell = "c1";
          this.touch(d);
          this.rerender();
        }, "lk-chip"),
      ),
    );

    // ------------------------------------------------ contenu de la case
    const c = (this.cell && sp.cells[this.cell]) || emptyCell();
    if (this.cell && !sp.cells[this.cell]) sp.cells[this.cell] = c;
    const cmd = h("input", { type: "text", class: "le-input mono", value: c.command ?? "", placeholder: "(shell seul)", "aria-label": "Commande" });
    cmd.oninput = () => {
      c.command = cmd.value || null;
      this.touch(d);
      const label = this.root?.querySelector<HTMLElement>(`.le-cell[data-cell="${CSS.escape(this.cell ?? "")}"] .le-cmd`);
      if (label) label.textContent = cmd.value || "shell";
    };
    const cwd = h("input", { type: "text", class: "le-input mono", value: c.cwd ?? "", placeholder: "dossier par défaut (ex. ~/projets/app)", "aria-label": "Dossier" });
    cwd.oninput = () => {
      c.cwd = cwd.value || null;
      this.touch(d);
    };
    const prof = h("select", { class: "le-input", "aria-label": "Profil" }, h("option", { value: "" }, "profil par défaut"), ...this.host.profiles().map((p) => h("option", { value: p.id }, p.name)));
    prof.value = c.profile ?? "";
    prof.onchange = () => {
      c.profile = prof.value || null;
      this.touch(d);
    };
    const chips = h(
      "div",
      { class: "lk-chips" },
      ...SUGGESTIONS.map(([v]) =>
        btn(v, () => {
          c.command = v;
          this.touch(d);
          this.rerender();
        }, `lk-chip${c.command === v ? " on" : ""}`),
      ).map((b, i) => ((b.title = SUGGESTIONS[i][1]), b)),
      btn("shell seul", () => {
        c.command = null;
        this.touch(d);
        this.rerender();
      }, `lk-chip${!c.command ? " on" : ""}`),
    );
    const props = h(
      "div",
      { class: "le-props" },
      h("h3", { class: "lk-h" }, `Case ${this.cell ? cellNames(sp.tree).indexOf(this.cell) + 1 : ""}`),
      h("label", { class: "le-field" }, h("span", {}, "Commande"), cmd),
      chips,
      h("label", { class: "le-field" }, h("span", {}, "Dossier"), cwd),
      h("label", { class: "le-field" }, h("span", {}, "Profil"), prof),
    );

    // ------------------------------------------------------------ pied
    const status = h("span", { class: "le-status" }, d.dirty ? "Modifications non enregistrées" : d.origId ? "Enregistrée dans layouts.toml" : "Pas encore enregistrée");
    const foot = h(
      "div",
      { class: "le-foot" },
      status,
      h("span", { class: "lk-flex" }),
      btn("Essayer", () => this.host.tryLayout(this.asDef(d))),
      d.dirty && d.origId ? btn("Annuler les changements", () => {
        this.drafts.delete(this.selected!);
        this.cell = null;
        this.rerender();
      }) : null,
      btn(this.busy ? "Enregistrement…" : "Enregistrer", () => void this.save(d), "lk-btn accent", this.busy || (!d.dirty && !!d.origId)),
    );

    const main = h(
      "section",
      { class: "le-main" },
      h("div", { class: "le-top" }, nameInput, startBtn),
      spaces,
      h("div", { class: "le-work" }, h("div", { class: "le-plan" }, canvas, tools), props),
      foot,
    );
    into.replaceChildren(h("div", { class: "le" }, aside, main));
  }

  private countDef(def: LayoutDef): number {
    const one = (w: { tree: GridNode | null; pane: unknown[] }) => (w.tree ? cellNames(w.tree).length : Math.max(1, w.pane.length));
    return def.workspace.length ? def.workspace.reduce((n, w) => n + one(w), 0) : one(def);
  }

  private rerender(): void {
    if (!this.root) return;
    const scroll = this.root.querySelector(".le-items")?.scrollTop ?? 0;
    this.render(this.root);
    const items = this.root.querySelector(".le-items");
    if (items) items.scrollTop = scroll;
  }

  private touch(d: Draft): void {
    if (d.dirty) return;
    d.dirty = true;
    const s = this.root?.querySelector(".le-status");
    if (s) s.textContent = "Modifications non enregistrées";
    const save = [...(this.root?.querySelectorAll<HTMLButtonElement>(".le-foot .lk-btn.accent") ?? [])].at(-1);
    if (save) save.disabled = false;
  }

  /** Plan : cases imbriquées, séparateurs à tirer. */
  private buildNode(n: GridNode, sp: EditSpace, d: Draft): HTMLElement {
    if (n.type === "cell") {
      const c = sp.cells[n.name];
      const idx = cellNames(sp.tree).indexOf(n.name) + 1;
      const el = h(
        "button",
        { type: "button", class: `le-cell${n.name === this.cell ? " on" : ""}`, "data-cell": n.name, "aria-pressed": String(n.name === this.cell) },
        h("span", { class: "le-num" }, String(idx)),
        h("span", { class: "le-cmd" }, c?.command || "shell"),
        c?.cwd ? h("span", { class: "le-cwd" }, c.cwd) : null,
      );
      el.onclick = () => {
        this.cell = n.name;
        this.rerender();
      };
      return el;
    }
    const a = h("div", { class: "le-child" }, this.buildNode(n.a, sp, d));
    const b = h("div", { class: "le-child" }, this.buildNode(n.b, sp, d));
    const setFlex = () => {
      a.style.flex = `${n.ratio} 1 0`;
      b.style.flex = `${1 - n.ratio} 1 0`;
    };
    setFlex();
    const gutter = h("div", { class: `le-gutter ${n.dir}`, title: `${Math.round(n.ratio * 100)} % / ${Math.round((1 - n.ratio) * 100)} % — tirer pour changer, double-clic : moitié-moitié` });
    const box = h("div", { class: `le-split ${n.dir}` }, a, gutter, b);
    gutter.onmousedown = (e) => {
      e.preventDefault();
      const r = box.getBoundingClientRect();
      const move = (ev: MouseEvent) => {
        const v = n.dir === "row" ? (ev.clientX - r.left) / r.width : (ev.clientY - r.top) / r.height;
        n.ratio = Math.round(Math.min(0.9, Math.max(0.1, v)) * 100) / 100;
        setFlex();
        gutter.title = `${Math.round(n.ratio * 100)} % / ${Math.round((1 - n.ratio) * 100)} %`;
      };
      const up = () => {
        document.removeEventListener("mousemove", move);
        document.removeEventListener("mouseup", up);
        this.touch(d);
      };
      document.addEventListener("mousemove", move);
      document.addEventListener("mouseup", up);
    };
    gutter.ondblclick = () => {
      n.ratio = 0.5;
      setFlex();
      this.touch(d);
    };
    return box;
  }

  private create(): void {
    const key = `new:${++this.newCount}`;
    this.drafts.set(key, { origId: null, name: `Nouvelle disposition ${this.newCount}`, spaces: [{ tree: gridOf(2, 2), cells: {} }], startup: false, dirty: true });
    const sp = this.drafts.get(key)!.spaces[0];
    for (const n of cellNames(sp.tree)) sp.cells[n] = emptyCell();
    this.selected = key;
    this.space = 0;
    this.cell = "c1";
    this.rerender();
  }

  private duplicate(): void {
    const d = this.draft(this.selected);
    if (!d) return;
    const key = `new:${++this.newCount}`;
    this.drafts.set(key, { origId: null, name: `${d.name} (copie)`, spaces: d.spaces.map(cloneSpace), startup: false, dirty: true });
    this.selected = key;
    this.space = 0;
    this.cell = null;
    this.rerender();
  }

  private async remove(): Promise<void> {
    const d = this.draft(this.selected);
    if (!d) return;
    if (!d.origId) {
      this.drafts.delete(this.selected!);
      this.selected = null;
      this.rerender();
      return;
    }
    const ok = await this.host.confirm("Supprimer la disposition ?", `« ${d.name} » sera retirée de layouts.toml (une sauvegarde est faite dans backups/).`, "Supprimer");
    if (!ok) return;
    try {
      await ipc.deleteLayout(d.origId);
      this.drafts.delete(this.selected!);
      this.selected = null;
      this.host.notice(`Disposition « ${d.name} » supprimée.`, "success");
    } catch (e) {
      this.host.notice(String(e), "error");
    }
  }

  private asDef(d: Draft): LayoutDef {
    const ws = d.spaces.map((s) => ({ name: "", arrangement: null, cwd: null, pane: [], grid: [], cells: s.cells, tree: s.tree }));
    return { id: d.origId ?? "essai", name: d.name || "Essai", arrangement: null, cwd: null, pane: [], grid: [], cells: {}, tree: null, workspace: ws };
  }

  private async save(d: Draft): Promise<void> {
    const name = d.name.trim();
    if (!name) return this.host.notice("Donnez un nom à la disposition.", "info");
    const id = slug(name) || "disposition";
    const clash = this.layouts().some((l) => l.id === id && l.id !== d.origId);
    if (clash) return this.host.notice(`Une autre disposition s'appelle déjà « ${id} » : choisissez un autre nom.`, "error");
    this.busy = true;
    this.rerender();
    try {
      await ipc.saveLayout(id, name, d.spaces.map(toSaved), d.startup, d.origId);
      // Démarrage décoché pour la disposition qui l'était : on revient à la session.
      if (!d.startup && this.host.config().main.startup.layout === (d.origId ?? id)) await this.host.setStartupLayout("");
      this.drafts.delete(this.selected!);
      this.selected = LayoutEditor.key(id);
      this.host.notice(`« ${name} » enregistrée${d.startup ? " — elle s'ouvrira au lancement" : ""}.`, "success");
    } catch (e) {
      this.host.notice(String(e), "error");
    } finally {
      this.busy = false;
      this.rerender();
    }
  }
}
