// Éditeur des règles de fenêtres (panneau Apparence › Règles).
//
// À gauche la liste des règles (ordre = priorité : la dernière l'emporte) ;
// à droite les conditions, les effets, un aperçu et les fenêtres ouvertes qui
// correspondent en ce moment. Tout reste un brouillon jusqu'à « Enregistrer »,
// qui réécrit rules.toml.

import * as ipc from "./ipc";
import { emptyRule, ruleMatches, type PaneFacts } from "./rules";
import type { Config, Profile, WindowRule } from "./types";
import { h } from "./ui";

export interface RulesEditorHost {
  config(): Config;
  profiles(): Profile[];
  /** Fenêtres ouvertes et ce que l'on sait d'elles (correspondances en direct). */
  paneFacts(): { label: string; facts: PaneFacts }[];
  confirm(title: string, body: string, label: string): Promise<boolean>;
  notice(text: string, kind?: "info" | "error" | "success"): void;
}

type CondKey = "profile" | "cwd" | "command" | "title" | "ssh";

const CONDITIONS: [CondKey, string, string][] = [
  ["ssh", "Hôte SSH", "prod  ·  ^srv-(eu|us)"],
  ["command", "Commande en cours", "^docker  ·  npm (run )?dev"],
  ["cwd", "Dossier courant", "projets[\\\\/]client"],
  ["profile", "Profil", "pwsh  ·  wsl-ubuntu"],
  ["title", "Titre de la fenêtre", "vim|nvim"],
];

const TEMPLATES: [string, Partial<WindowRule>][] = [
  ["Production SSH", { name: "Production", ssh: "prod", border: "#f38ba8", tint: "#f38ba8", label: "PROD", confirm_close: true }],
  ["Conteneurs", { name: "Conteneurs", command: "^docker (run|exec|compose)", border: "#89b4fa", label: "docker" }],
  ["Serveur de dev", { name: "Serveur de dev", command: "npm (run )?dev|vite|cargo watch", opacity: 0.85, notify: true }],
  ["Éditeur", { name: "Éditeur", command: "^n?vim|^hx|^micro", label: "édition", font_size: 15 }],
];

const SWATCHES = ["#f38ba8", "#fab387", "#f9e2af", "#a6e3a1", "#94e2d5", "#89b4fa", "#cba6f7", "#f5c2e7"];

export class RulesEditor {
  /** Brouillon de toutes les règles (null : identique à la configuration). */
  private draft: WindowRule[] | null = null;
  private selected = 0;
  private root: HTMLElement | null = null;
  private busy = false;

  constructor(private host: RulesEditorHost) {}

  private rules(): WindowRule[] {
    if (!this.draft) this.draft = structuredClone(this.host.config().rules ?? []);
    return this.draft;
  }

  private get dirty(): boolean {
    return !!this.draft && JSON.stringify(this.draft) !== JSON.stringify(this.host.config().rules ?? []);
  }

  private rerender(): void {
    if (this.root) this.render(this.root);
  }

  render(into: HTMLElement): void {
    this.root = into;
    if (this.draft && !this.dirty) this.draft = null;
    const rules = this.rules();
    this.selected = Math.max(0, Math.min(this.selected, rules.length - 1));
    const r = rules[this.selected] as WindowRule | undefined;
    const btn = (label: string, run: () => void, cls = "lk-btn", disabled = false) => {
      const b = h("button", { type: "button", class: cls }, label);
      b.disabled = disabled;
      b.onclick = run;
      return b;
    };
    const panes = this.host.paneFacts();

    // ------------------------------------------------------------- liste
    const list = h(
      "div",
      { class: "le-items", role: "listbox", "aria-label": "Règles" },
      ...rules.map((rule, i) => {
        const n = panes.filter((p) => ruleMatches(rule, p.facts)).length;
        const b = h(
          "button",
          { type: "button", class: `le-item${i === this.selected ? " on" : ""}${rule.enabled ? "" : " off"}`, role: "option", "aria-selected": String(i === this.selected) },
          h("strong", {}, h("span", { class: "ru-dot", style: `background:${rule.border ?? rule.tint ?? "var(--muted)"}` }), rule.name || `Règle ${i + 1}`),
          h("span", { class: "le-meta" }, `${summary(rule)}${rule.enabled ? (n ? ` · active sur ${n}` : "") : " · désactivée"}`),
        );
        b.onclick = () => {
          this.selected = i;
          this.rerender();
        };
        return b;
      }),
    );
    const move = (d: -1 | 1) => {
      const j = this.selected + d;
      if (j < 0 || j >= rules.length) return;
      [rules[this.selected], rules[j]] = [rules[j], rules[this.selected]];
      this.selected = j;
      this.rerender();
    };
    const add = (tpl: Partial<WindowRule> = {}) => {
      if (rules.length >= 64) return this.host.notice("64 règles au plus.", "info");
      rules.push({ ...emptyRule(), name: `Règle ${rules.length + 1}`, ...tpl });
      this.selected = rules.length - 1;
      this.rerender();
    };
    const aside = h(
      "aside",
      { class: "le-list" },
      h("h3", { class: "lk-h" }, "Règles"),
      rules.length ? list : h("p", { class: "lk-note soft" }, "Aucune règle pour l'instant."),
      h(
        "div",
        { class: "le-list-actions" },
        btn("+ Nouvelle", () => add(), "lk-btn accent"),
        btn("Dupliquer", () => r && add({ ...structuredClone(r), name: `${r.name || "Règle"} (copie)` }), "lk-btn", !r),
        btn("Supprimer", () => {
          if (!r) return;
          rules.splice(this.selected, 1);
          this.selected = Math.max(0, this.selected - 1);
          this.rerender();
        }, "lk-btn", !r),
        btn("↑", () => move(-1), "lk-btn", !r || this.selected === 0),
        btn("↓", () => move(1), "lk-btn", !r || this.selected >= rules.length - 1),
      ),
      h("p", { class: "lk-note soft" }, "Ordre = priorité : si deux règles changent la même chose, celle du bas l'emporte."),
      h("h3", { class: "lk-h" }, "Modèles"),
      h("div", { class: "le-list-actions" }, ...TEMPLATES.map(([label, tpl]) => btn(label, () => add(tpl), "lk-chip"))),
    );

    const foot = h(
      "div",
      { class: "le-foot" },
      h("span", { class: "le-status" }, this.dirty ? "Modifications non enregistrées" : "Enregistré dans rules.toml"),
      h("span", { class: "lk-flex" }),
      btn("Annuler les changements", () => {
        this.draft = null;
        this.rerender();
      }, "lk-btn", !this.dirty || this.busy),
      btn(this.busy ? "Enregistrement…" : "Enregistrer", () => void this.save(), "lk-btn accent", !this.dirty || this.busy),
    );

    if (!r) {
      into.replaceChildren(
        h("div", { class: "le" }, aside, h("section", { class: "le-main le-empty" }, h("p", {}, "« + Nouvelle » ou un modèle pour créer une règle."), foot)),
      );
      return;
    }

    // ------------------------------------------------------- en-tête
    const name = h("input", { type: "text", class: "le-name", value: r.name, maxlength: "60", "aria-label": "Nom de la règle", placeholder: "Nom de la règle" });
    name.oninput = () => {
      r.name = name.value;
      this.refreshStatus();
    };
    name.onchange = () => this.rerender();
    const enabled = btn(r.enabled ? "Active" : "Désactivée", () => {
      r.enabled = !r.enabled;
      this.rerender();
    }, `lk-chip wide${r.enabled ? " on" : ""}`);

    // ------------------------------------------------------ conditions
    const profiles = this.host.profiles();
    const datalist = h("datalist", { id: "ru-profiles" }, ...profiles.map((p) => h("option", { value: p.id }, p.name)));
    const conds = h(
      "div",
      { class: "le-props ru-block" },
      h("h3", { class: "lk-h" }, "Quand la fenêtre correspond à…"),
      h("p", { class: "lk-note soft" }, "Toutes les conditions remplies doivent correspondre. Texte simple ou expression régulière, sans distinction de majuscules."),
      ...CONDITIONS.map(([k, label, ph]) => {
        const input = h("input", {
          type: "text",
          class: "le-input mono",
          value: r[k] ?? "",
          placeholder: ph,
          spellcheck: "false",
          ...(k === "profile" ? { list: "ru-profiles" } : {}),
        });
        input.oninput = () => {
          r[k] = input.value.trim() ? input.value : null;
          this.refreshMatches(r);
          this.refreshStatus();
        };
        input.onchange = () => this.rerender();
        return h("label", { class: "le-field" }, label, input);
      }),
      datalist,
    );

    // ---------------------------------------------------------- effets
    const color = (key: "border" | "tint", label: string) => {
      const row = h("div", { class: "ru-swatches" });
      const pick = (c: string | null) => {
        r[key] = c;
        this.rerender();
      };
      const none = btn("aucune", () => pick(null), `ru-sw none${r[key] ? "" : " on"}`);
      row.append(none);
      for (const c of SWATCHES) {
        const s = btn("", () => pick(c), `ru-sw${r[key]?.toLowerCase() === c ? " on" : ""}`);
        s.style.background = c;
        s.title = c;
        row.append(s);
      }
      const custom = h("input", { type: "color", class: "ru-color", value: r[key] ?? "#89b4fa", title: "Autre couleur" });
      custom.onchange = () => pick(custom.value);
      row.append(custom);
      return h("div", { class: "le-field" }, label, row);
    };
    const label = h("input", { type: "text", class: "le-input", value: r.label ?? "", maxlength: "16", placeholder: "PROD, docker…" });
    label.oninput = () => {
      r.label = label.value.trim() ? label.value : null;
      this.refreshStatus();
    };
    label.onchange = () => this.rerender();
    const themes = Object.entries(this.host.config().themes);
    const theme = h(
      "select",
      { class: "le-input" },
      h("option", { value: "" }, "— inchangé —"),
      ...themes.map(([id, t]) => h("option", { value: id }, t.name || id)),
    ) as HTMLSelectElement;
    theme.value = r.theme ?? "";
    theme.onchange = () => {
      r.theme = theme.value || null;
      this.rerender();
    };
    const slider = (key: "opacity" | "font_size", min: number, max: number, step: number, def: number, fmt: (v: number) => string) => {
      const on = r[key] != null;
      const val = r[key] ?? def;
      const out = h("span", { class: "ru-val" }, on ? fmt(val) : "inchangée");
      const range = h("input", { type: "range", min: String(min), max: String(max), step: String(step), value: String(val) });
      range.disabled = !on;
      range.oninput = () => {
        r[key] = Number(range.value);
        out.textContent = fmt(Number(range.value));
        this.refreshStatus();
      };
      const toggle = btn(on ? "oui" : "non", () => {
        r[key] = on ? null : def;
        this.rerender();
      }, `lk-chip${on ? " on" : ""}`);
      return h("div", { class: "ru-slider" }, toggle, range, out);
    };
    const flag = (key: "confirm_close" | "notify", text: string) =>
      btn(text, () => {
        r[key] = r[key] ? null : true;
        this.rerender();
      }, `lk-chip wide${r[key] ? " on" : ""}`);
    const effects = h(
      "div",
      { class: "le-props ru-block" },
      h("h3", { class: "lk-h" }, "…alors"),
      color("border", "Bordure"),
      color("tint", "Voile coloré sur le fond"),
      h("label", { class: "le-field" }, "Étiquette dans l'en-tête", label),
      h("label", { class: "le-field" }, "Thème du terminal", theme),
      h("div", { class: "le-field" }, "Opacité", slider("opacity", 0.2, 1, 0.05, 0.85, (v) => `${Math.round(v * 100)} %`)),
      h("div", { class: "le-field" }, "Taille du texte", slider("font_size", 6, 32, 0.5, 15, (v) => `${v} px`)),
      h("div", { class: "ru-flags" }, flag("confirm_close", "Demander avant de fermer"), flag("notify", "Notifier à la fin de chaque commande")),
    );

    // ----------------------------------------------- aperçu et correspondances
    const prev = h(
      "div",
      { class: `ru-preview${r.border ? " b" : ""}`, style: `${r.border ? `--rule-border:${r.border};` : ""}${r.tint ? `--rule-tint:${r.tint};` : ""}${r.opacity != null ? `opacity:${r.opacity};` : ""}` },
      h("div", { class: "ru-prev-head" }, h("span", { class: "ru-prev-title" }, r.ssh ? `ssh ${plain(r.ssh)}` : (plain(r.command).split(" ")[0] || "pwsh")), r.label ? h("span", { class: "ph-rule" }, r.label) : null),
      h("div", { class: `ru-prev-body${r.tint ? " t" : ""}` }, h("span", { class: "ru-prompt" }, "❯ "), h("span", {}, plain(r.command) || "ls")),
    );
    const matchesBox = h("div", { class: "ru-matches" });
    const side = h("div", { class: "ru-side" }, h("h3", { class: "lk-h" }, "Aperçu"), prev, h("h3", { class: "lk-h" }, "En ce moment"), matchesBox);

    into.replaceChildren(
      h(
        "div",
        { class: "le" },
        aside,
        h(
          "section",
          { class: "le-main" },
          h("div", { class: "le-top" }, name, enabled),
          h("div", { class: "ru-work" }, h("div", { class: "ru-col" }, conds, effects), side),
          foot,
        ),
      ),
    );
    this.refreshMatches(r);
  }

  /** Fenêtres ouvertes qui correspondent à la règle (sans tout redessiner). */
  private refreshMatches(r: WindowRule): void {
    const box = this.root?.querySelector(".ru-matches");
    if (!box) return;
    const panes = this.host.paneFacts();
    const hit = panes.filter((p) => ruleMatches({ ...r, enabled: true }, p.facts));
    box.replaceChildren(
      !r.profile && !r.cwd && !r.command && !r.title && !r.ssh
        ? h("p", { class: "lk-note soft" }, "Ajoutez au moins une condition.")
        : hit.length
          ? h("ul", { class: "ru-hits" }, ...hit.map((p) => h("li", {}, "✓ ", p.label)))
          : h("p", { class: "lk-note soft" }, `Aucune fenêtre ouverte ne correspond (${panes.length} en tout). Les conditions sont revérifiées à chaque commande.`),
    );
  }

  private refreshStatus(): void {
    const st = this.root?.querySelector(".le-status");
    if (st) st.textContent = this.dirty ? "Modifications non enregistrées" : "Enregistré dans rules.toml";
    const btns = this.root?.querySelectorAll<HTMLButtonElement>(".le-foot button");
    btns?.forEach((b) => (b.disabled = !this.dirty || this.busy));
  }

  private async save(): Promise<void> {
    if (!this.draft) return;
    this.busy = true;
    this.rerender();
    try {
      await ipc.saveRules(this.draft);
      this.draft = null;
      this.host.notice("Règles enregistrées", "success");
    } catch (e) {
      this.host.notice(String(e), "error");
    } finally {
      this.busy = false;
      this.rerender();
    }
  }

  /** Brouillon non enregistré : à confirmer avant de fermer le panneau. */
  get hasChanges(): boolean {
    return this.dirty;
  }
}

/** Exemple lisible tiré d'une expression : « ^docker (run|exec) » → « docker run ». */
function plain(re: string | null): string {
  if (!re) return "";
  return re
    .split("|")[0]
    .replace(/\\[dws]\+?|[\^$\\()[\]?*+{}]/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

/** « ssh ~ prod · bordure, PROD » */
function summary(r: WindowRule): string {
  const c = [r.ssh && `ssh ~ ${r.ssh}`, r.command && `cmd ~ ${r.command}`, r.cwd && `dossier ~ ${r.cwd}`, r.profile && `profil ~ ${r.profile}`, r.title && `titre ~ ${r.title}`].filter(Boolean);
  return c.length ? String(c[0]) + (c.length > 1 ? ` +${c.length - 1}` : "") : "sans condition";
}
