// Panneau Apparence : choisir le mode, le style des fenêtres, l'opacité,
// l'effet de fond, les coins, l'écart et la ligne de commande en voyant le
// résultat. Chaque choix est écrit tout de suite (appearance.toml, main.toml)
// et la configuration rechargée redessine le panneau.

import type { LookValue } from "./ipc";
import { LayoutEditor, type LayoutEditorHost } from "./layouteditor";
import { RulesEditor, type RulesEditorHost } from "./ruleseditor";
import { effectiveEffect, effectiveOpacity, effectiveStyle, isTiling } from "./theme";
import type { Arrangement, Config, MonitorInfo, StartPosition, Theme } from "./types";
import { h } from "./ui";

export interface LookHost extends LayoutEditorHost, RulesEditorHost {
  config(): Config;
  currentTheme(): Theme;
  setLooks(entries: [string, LookValue][], label?: string): Promise<void>;
  /** Règle l'opacité (quitte Mica, opaque, en le signalant). */
  setOpacity(value: number): Promise<void>;
  /** Disposition de l'espace affiché. */
  arrangement(): Arrangement;
  setArrangement(a: Arrangement): void;
  pickWallpaper(): Promise<void>;
  themeFromWallpaper(): Promise<void>;
  monitors(): Promise<MonitorInfo[]>;
  applyWindowNow(): Promise<void>;
  saveLayoutDialog(): Promise<void>;
}

export type LookPage = "settings" | "layouts" | "rules";

const START_WINDOWS: [string, string][] = [
  ["default", "Par défaut"],
  ["windowed", "Fenêtrée"],
  ["maximized", "Agrandie"],
  ["fullscreen", "Plein écran"],
];

const POSITIONS: StartPosition[] = ["top-left", "top", "top-right", "left", "center", "right", "bottom-left", "bottom", "bottom-right"];

/** Place relative (0…1) de la fenêtre dans l'écran selon `position`. */
function placeIn(pos: StartPosition, w: number, h: number): [number, number] {
  const fx = pos.endsWith("left") || pos === "left" ? 0 : pos.endsWith("right") || pos === "right" ? 1 - w : (1 - w) / 2;
  const fy = pos.startsWith("top") ? 0 : pos.startsWith("bottom") ? 1 - h : (1 - h) / 2;
  return [fx, fy];
}

const ARRANGEMENTS: [Arrangement, string, string][] = [
  ["dwindle", "Dwindle", "chaque fenêtre divise celle d'où elle vient"],
  ["master", "Master", "une grande à gauche, les autres empilées"],
  ["columns", "Colonnes", "toutes côte à côte"],
];

const FITS: [string, string][] = [
  ["cover", "Remplir"],
  ["contain", "Entière"],
  ["center", "Centrée"],
  ["tile", "Mosaïque"],
];

interface Values {
  mode: "classic" | "tiling";
  style: string;
  opacity: number;
  effect: string;
  radius: number;
  gap: number;
  prompt: string;
  topbar: string;
}

const MODES: { id: Values["mode"]; name: string; desc: string }[] = [
  { id: "tiling", name: "Bureau en tuiles", desc: "Comme sous Arch : rien autour des fenêtres, un en-tête pour les tenir, Ctrl+Q ferme." },
  { id: "classic", name: "Fenêtre classique", desc: "Barre d'onglets en haut, boutons réduire, agrandir et fermer." },
];

const STYLES: [string, string][] = [
  ["glass", "Verre"],
  ["brackets", "Crochets"],
  ["outline", "Trait"],
  ["neon", "Néon"],
  ["frost", "Givre"],
  ["solid", "Opaque"],
];

const EFFECTS: [string, string, string][] = [
  ["none", "Aucun", "fond d'écran net"],
  ["acrylic", "Acrylique", "flouté"],
  ["blur", "Flou", "très flouté"],
  ["mica", "Mica", "opaque, sans transparence"],
];

const PROMPTS: [string, string, string][] = [
  ["capsule", "Capsule", "[▒ Λ ~ ▒]   ❯"],
  ["slant", "Biseau", " user ◤ ~/dev ◤ ›"],
  ["hairline", "Trait fin", "~/dev ───── ✓ 11:14"],
  ["ghost", "Fantôme", "❯         ~/dev · main"],
  ["rail", "Rail", "┃ ~/dev on main"],
  ["tags", "Étiquettes", " ~/dev   main  ✓ ❯"],
];

const MORE_PROMPTS: [string, string, string][] = [
  ["twoline", "Deux lignes", "╭─ user in ~/dev"],
  ["powerline", "Powerline", " USER  ~/dev  main"],
  ["pills", "Pastilles", "(~/dev) (main) ❯"],
  ["minimal", "Minimal", "dev ❯"],
  ["brackets", "Crochets", "[user@pc dev]$"],
  ["breadcrumb", "Fil d'Ariane", "~ / dev  ›"],
  ["box", "Cadre", "┌─[11:14]─[~/dev]"],
  ["badge", "Badge", " USER ▸ ~/dev"],
  ["classic", "Classique", "user:~/dev λ"],
];

const CHECK = () => {
  const s = h("span", { class: "lk-check", "aria-hidden": "true" });
  s.innerHTML = '<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>';
  return s;
};

export class LookPanel {
  private overlay: HTMLDivElement | null = null;
  private atOpen: Values | null = null;
  private more = false;
  private scrollTop = 0;
  private screens: MonitorInfo[] = [];
  /** Page affichée : les réglages, ou l'éditeur de dispositions. */
  private page: LookPage = "settings";
  private editor: LayoutEditor;
  private rulesEditor: RulesEditor;

  constructor(private host: LookHost) {
    this.editor = new LayoutEditor(host);
    this.rulesEditor = new RulesEditor(host);
  }

  get open(): boolean {
    return this.overlay != null;
  }

  private read(): Values {
    const cfg = this.host.config();
    const theme = this.host.currentTheme();
    return {
      mode: isTiling(cfg) ? "tiling" : "classic",
      style: effectiveStyle(cfg),
      opacity: Math.round(effectiveOpacity(cfg, theme) * 100),
      effect: effectiveEffect(cfg, theme),
      radius: cfg.appearance.window.radius,
      gap: cfg.appearance.window.gap,
      prompt: cfg.appearance.prompt.style ?? theme.prompt.style ?? "twoline",
      topbar: cfg.main.topbar.style ?? "tabs",
    };
  }

  show(page: LookPage = "settings", layout?: string): void {
    this.page = page;
    if (layout) this.editor.select(layout);
    if (this.overlay) {
      this.render();
      return;
    }
    this.atOpen = this.read();
    this.more = !PROMPTS.some(([id]) => id === this.atOpen!.prompt);
    const overlay = h("div", { class: "overlay lk-overlay" });
    overlay.onmousedown = (e) => {
      if (e.target === overlay) this.close();
    };
    this.overlay = overlay;
    document.addEventListener("keydown", this.onKey, true);
    document.body.append(overlay);
    this.render();
    void this.host.monitors().then((m) => {
      this.screens = m;
      if (this.overlay) this.render();
    });
    overlay.querySelector<HTMLElement>(".lk-close")?.focus();
  }

  close(): void {
    if (!this.overlay) return;
    this.overlay.remove();
    this.overlay = null;
    document.removeEventListener("keydown", this.onKey, true);
    document.dispatchEvent(new CustomEvent("aether:overlay-closed"));
  }

  /** La configuration a été rechargée : on redessine avec les nouvelles valeurs. */
  refresh(): void {
    if (this.overlay) this.render();
  }

  private onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      this.close();
    }
  };

  private set(entries: [string, LookValue][]): void {
    void this.host.setLooks(entries);
  }

  private card(selected: boolean, onPick: () => void, cls: string, ...children: (Node | string | null)[]): HTMLButtonElement {
    const b = h("button", { type: "button", class: `lk-opt ${cls}${selected ? " on" : ""}`, "aria-pressed": String(selected) }, ...children);
    if (selected) b.append(CHECK());
    b.onclick = onPick;
    return b;
  }

  private section(title: string, ...children: (Node | null)[]): HTMLElement {
    return h("section", { class: "lk-section" }, h("h3", { class: "lk-h" }, title), ...children.filter((c): c is Node => c != null));
  }

  private slider(label: string, value: number, min: number, max: number, step: number, unit: string, onInput: (v: number) => void, onCommit: (v: number) => void): HTMLElement {
    const out = h("span", { class: "lk-val" }, `${value} ${unit}`);
    const input = h("input", { type: "range", min: String(min), max: String(max), step: String(step), value: String(value), "aria-label": label });
    input.oninput = () => {
      out.textContent = `${input.value} ${unit}`;
      onInput(Number(input.value));
    };
    input.onchange = () => onCommit(Number(input.value));
    return h("label", { class: "lk-slider" }, h("span", { class: "lk-slider-head" }, h("span", {}, label), out), input);
  }

  private render(): void {
    const ov = this.overlay!;
    const prevBody = ov.querySelector(".lk-settings");
    if (prevBody) this.scrollTop = prevBody.scrollTop;
    const v = this.read();

    // ---------------------------------------------------------------- aperçu
    const preview = h("div", { class: "lk-preview", "data-style": v.style, "data-effect": v.effect, "data-mode": v.mode, "aria-hidden": "true" });
    const setPreviewVars = (o: number, r: number, g: number) => {
      preview.style.setProperty("--o", String(o / 100));
      preview.style.setProperty("--r", `${r}px`);
      preview.style.setProperty("--g", `${g}px`);
    };
    setPreviewVars(v.opacity, v.radius, v.gap);
    const sampleOf = (id: string) => [...PROMPTS, ...MORE_PROMPTS].find(([p]) => p === id)?.[2] ?? "❯";
    const previewParts: (Node | null)[] = [
      h("span", { class: "lk-wall" }, h("span", { class: "dot a" }), h("span", { class: "dot b" })),
      h("span", { class: "lk-veil" }),
      v.mode === "classic" ? h("span", { class: "lk-tabs" }, h("span", { class: "t on" }, "pwsh"), h("span", { class: "t" }, "pwsh")) : null,
      h(
        "span",
        { class: "lk-grid" },
        h("span", { class: "lk-p on" }, v.mode === "tiling" ? h("span", { class: "lk-ph" }) : null, h("span", { class: "lk-pl" }, sampleOf(v.prompt))),
        h("span", { class: "lk-p" }, v.mode === "tiling" ? h("span", { class: "lk-ph" }) : null),
      ),
    ];
    preview.append(...previewParts.filter((n): n is Node => n != null));

    // --------------------------------------------------------------- réglages
    const modes = h(
      "div",
      { class: "lk-row two" },
      ...MODES.map((m) =>
        this.card(
          v.mode === m.id,
          () => this.set([["mode", m.id]]),
          "lk-mode",
          h("span", { class: `lk-mini ${m.id}` }, m.id === "classic" ? h("span", { class: "bar" }) : null, h("span", { class: "pa" }), h("span", { class: "pb" })),
          h("span", { class: "lk-text" }, h("strong", {}, m.name), h("span", { class: "lk-desc" }, m.desc)),
        ),
      ),
    );

    const styles = h(
      "div",
      { class: "lk-row six" },
      ...STYLES.map(([id, name]) =>
        this.card(v.style === id, () => this.set([["window.style", id]]), "lk-style", h("span", { class: `lk-thumb st-${id}` }, h("span", { class: "pa" }), h("span", { class: "pb" })), h("strong", {}, name)),
      ),
    );

    const effects = h(
      "div",
      { class: "lk-row four" },
      ...EFFECTS.map(([id, name, desc]) =>
        this.card(
          v.effect === id,
          () => this.set([["window.effect", id]]),
          "lk-effect",
          h("span", { class: `lk-thumb ef-${id}` }, h("span", { class: "lk-wall" }, h("span", { class: "dot a" }), h("span", { class: "dot b" })), h("span", { class: "lk-veil" })),
          h("strong", {}, name),
          h("span", { class: "lk-desc" }, desc),
        ),
      ),
    );
    const micaNote = v.effect === "mica" && v.opacity < 100 ? h("p", { class: "lk-note" }, "Mica est un fond opaque : la transparence ne se voit pas. Choisissez Aucun ou Acrylique.") : null;

    const presets = h(
      "div",
      { class: "lk-chips" },
      ...[100, 70, 50, 35, 20].map((p) => {
        const b = h("button", { type: "button", class: `lk-chip${v.opacity === p ? " on" : ""}`, "aria-pressed": String(v.opacity === p) }, `${p} %`);
        b.onclick = () => void this.host.setOpacity(p / 100);
        return b;
      }),
    );
    let o = v.opacity;
    let r = v.radius;
    let g = v.gap;
    const tuning = h(
      "div",
      { class: "lk-tuning" },
      this.slider("Opacité des fenêtres", v.opacity, 5, 100, 5, "%", (x) => setPreviewVars((o = x), r, g), (x) => void this.host.setOpacity(x / 100)),
      presets,
      this.slider("Coins", v.radius, 0, 20, 1, "px", (x) => setPreviewVars(o, (r = x), g), (x) => this.set([["window.radius", x]])),
      this.slider("Écart entre fenêtres", v.gap, 0, 32, 1, "px", (x) => setPreviewVars(o, r, (g = x)), (x) => this.set([["window.gap", x]])),
    );

    const promptCard = ([id, name, sample]: [string, string, string]) =>
      this.card(v.prompt === id, () => this.set([["prompt.style", id]]), "lk-prompt", h("span", { class: "lk-desc" }, name), h("code", {}, sample));
    const moreBtn = h("button", { type: "button", class: "lk-more" }, this.more ? "Moins de formes" : `Plus de formes (${MORE_PROMPTS.length})`);
    moreBtn.onclick = () => {
      this.more = !this.more;
      this.render();
    };
    const prompts = h("div", { class: "lk-row three" }, ...PROMPTS.map(promptCard), ...(this.more ? MORE_PROMPTS.map(promptCard) : []));

    const topbar =
      v.mode === "classic"
        ? this.section(
            "Barre du haut",
            h(
              "div",
              { class: "lk-chips" },
              ...[
                ["tabs", "Onglets"],
                ["pills", "Capsules flottantes"],
              ].map(([id, name]) => {
                const b = h("button", { type: "button", class: `lk-chip wide${v.topbar === id ? " on" : ""}`, "aria-pressed": String(v.topbar === id) }, name);
                b.onclick = () => this.set([["topbar.enabled", true], ["topbar.style", id]]);
                return b;
              }),
            ),
          )
        : null;

    // ------------------------------------------------------ disposition
    const cfg = this.host.config();
    const arr = this.host.arrangement();
    const arrangements = h(
      "div",
      { class: "lk-row three" },
      ...ARRANGEMENTS.map(([id, name, desc]) =>
        this.card(
          arr === id,
          () => this.host.setArrangement(id),
          "lk-arr",
          h("span", { class: `lk-arr-thumb ar-${id}` }, h("span", {}), h("span", {}), h("span", {})),
          h("strong", {}, name),
          h("span", { class: "lk-desc" }, desc),
        ),
      ),
    );
    const ratio = Math.round(cfg.appearance.tiling.master_ratio * 100);
    const arrangementSection = this.section(
      "Disposition des fenêtres",
      arrangements,
      arr === "master" ? this.slider("Part de la grande fenêtre", ratio, 20, 80, 5, "%", () => {}, (x) => this.set([["tiling.master_ratio", x / 100]])) : null,
      h("p", { class: "lk-note soft" }, "Alt+A change la disposition de l'espace en cours. Alt+G groupe deux fenêtres en onglets."),
    );

    // ---------------------------------------------------- fond d'écran
    const bg = cfg.appearance.background;
    const file = bg.image ? bg.image.split(/[\\/]/).pop() : null;
    const pick = h("button", { type: "button", class: "lk-btn" }, bg.image ? "Changer d'image…" : "Choisir une image…");
    pick.onclick = () => void this.host.pickWallpaper();
    const clear = bg.image ? h("button", { type: "button", class: "lk-btn" }, "Retirer") : null;
    if (clear) clear.onclick = () => this.set([["background.image", ""]]);
    const fromImage = bg.image ? h("button", { type: "button", class: "lk-btn accent" }, "Créer un thème assorti") : null;
    if (fromImage) fromImage.onclick = () => void this.host.themeFromWallpaper();
    const fits = h(
      "div",
      { class: "lk-chips" },
      ...FITS.map(([id, name]) => {
        const b = h("button", { type: "button", class: `lk-chip${bg.fit === id ? " on" : ""}`, "aria-pressed": String(bg.fit === id) }, name);
        b.onclick = () => this.set([["background.fit", id]]);
        return b;
      }),
    );
    const wallpaper = this.section(
      "Fond d'écran",
      h("div", { class: "lk-wp-row" }, h("span", { class: `lk-wp-name${file ? "" : " none"}` }, file ?? "Aucune image : le bureau Windows se voit à travers"), pick, clear),
      bg.image
        ? h(
            "div",
            { class: "lk-tuning" },
            this.slider("Flou", bg.blur, 0, 40, 2, "px", () => {}, (x) => this.set([["background.blur", x]])),
            this.slider("Assombrir", Math.round(bg.dim * 100), 0, 90, 5, "%", () => {}, (x) => this.set([["background.dim", x / 100]])),
            fits,
            h("div", { class: "lk-wp-row" }, fromImage, h("span", { class: "lk-desc" }, "fond, accent et 16 couleurs tirés de l'image")),
          )
        : null,
    );

    // ------------------------------------------------------- animations
    const chipRow = (list: [string, string][], current: string, key: string) =>
      h(
        "div",
        { class: "lk-chips" },
        ...list.map(([id, name]) => {
          const b = h("button", { type: "button", class: `lk-chip${current === id ? " on" : ""}`, "aria-pressed": String(current === id) }, name);
          b.onclick = () => this.set([[key, id]]);
          return b;
        }),
      );
    const an = cfg.animations;
    const animations = this.section(
      "Animations",
      h("span", { class: "lk-label" }, "Ouverture des fenêtres"),
      chipRow([["pop", "Zoom"], ["slide", "Glisse"], ["fade", "Fondu"], ["none", "Aucune"]], an.enabled ? an.windows : "none", "animations.windows"),
      h("span", { class: "lk-label" }, "Changement d'espace"),
      chipRow([["slide", "Glisse"], ["fade", "Fondu"], ["none", "Aucune"]], an.enabled ? an.workspaces : "none", "animations.workspaces"),
    );

    // ------------------------------------------------------ effets visuels
    const fx = cfg.appearance.effects ?? { crt: "off", cursor_trail: false };
    const trailBtn = h("button", { type: "button", class: `lk-chip wide${fx.cursor_trail ? " on" : ""}`, "aria-pressed": String(fx.cursor_trail) }, fx.cursor_trail ? "Traînée du curseur : oui" : "Traînée du curseur : non");
    trailBtn.onclick = () => this.set([["effects.cursor_trail", !fx.cursor_trail]]);
    const gpu = cfg.main.general.gpu ?? true;
    const gpuBtn = h("button", { type: "button", class: `lk-chip wide${gpu ? " on" : ""}`, "aria-pressed": String(gpu) }, gpu ? "Rendu GPU : oui" : "Rendu GPU : non");
    gpuBtn.onclick = () => this.set([["general.gpu", !gpu]]);
    const visual = this.section(
      "Effets visuels",
      h("span", { class: "lk-label" }, "Écran cathodique (CRT)"),
      chipRow([["off", "Aucun"], ["subtle", "Discret"], ["strong", "Rétro"]], fx.crt, "effects.crt"),
      h("span", { class: "lk-desc" }, "Lignes de balayage et vignette ; « Rétro » ajoute la lueur et un léger scintillement."),
      h("div", { class: "lk-chips" }, trailBtn),
      h("span", { class: "lk-desc" }, "Le curseur laisse une traînée quand il saute d'un endroit à l'autre."),
      h("div", { class: "lk-chips" }, gpuBtn),
      h("span", { class: "lk-desc" }, "Rendu du texte par la carte graphique. Coupez-le si le texte s'affiche en blocs illisibles."),
    );

    // ----------------------------------------------------------- confort
    const restore = cfg.main.session.restore;
    const restoreBtn = h("button", { type: "button", class: `lk-chip wide${restore ? " on" : ""}`, "aria-pressed": String(restore) }, restore ? "Rouvrir la session : oui" : "Rouvrir la session : non");
    restoreBtn.onclick = () => this.set([["session.restore", !restore]]);
    const comfort = this.section(
      "Au quotidien",
      h("div", { class: "lk-chips" }, restoreBtn),
      h("span", { class: "lk-label" }, "Prévenir quand une longue commande se termine hors de vue"),
      h(
        "div",
        { class: "lk-chips" },
        ...[0, 5, 10, 30, 60].map((n) => {
          const on = cfg.main.notifications.long_command === n;
          const b = h("button", { type: "button", class: `lk-chip${on ? " on" : ""}`, "aria-pressed": String(on) }, n === 0 ? "Jamais" : `≥ ${n} s`);
          b.onclick = () => this.set([["notifications.long_command", n]]);
          return b;
        }),
      ),
    );

    // ------------------------------------------------------------ démarrage
    const st = cfg.main.startup;
    const chip = (on: boolean, label: string, run: () => void, wide = false) => {
      const b = h("button", { type: "button", class: `lk-chip${wide ? " wide" : ""}${on ? " on" : ""}`, "aria-pressed": String(on) }, label);
      b.onclick = run;
      return b;
    };
    const autostart = cfg.main.general.launch_at_startup;
    // Carte des écrans, à l'échelle ; la fenêtre fenêtrée y est dessinée.
    const map = h("div", { class: "lk-screens", role: "group", "aria-label": "Écran de démarrage" });
    if (this.screens.length) {
      const minX = Math.min(...this.screens.map((m) => m.x));
      const minY = Math.min(...this.screens.map((m) => m.y));
      const maxX = Math.max(...this.screens.map((m) => m.x + m.width));
      const maxY = Math.max(...this.screens.map((m) => m.y + m.height));
      const scale = Math.min(320 / (maxX - minX), 110 / (maxY - minY));
      map.style.width = `${Math.round((maxX - minX) * scale)}px`;
      map.style.height = `${Math.round((maxY - minY) * scale)}px`;
      for (const m of this.screens) {
        const on = st.monitor === m.index || (st.monitor > this.screens.length && m.index === 1);
        const b = h(
          "button",
          { type: "button", class: `lk-screen${on ? " on" : ""}`, title: `${m.name} · ${m.width}×${m.height}${m.primary ? " · principal" : ""}`, "aria-pressed": String(on) },
          h("span", { class: "lk-screen-n" }, `${m.index}${m.primary ? " ★" : ""}`),
        );
        Object.assign(b.style, {
          left: `${Math.round((m.x - minX) * scale)}px`,
          top: `${Math.round((m.y - minY) * scale)}px`,
          width: `${Math.round(m.width * scale) - 3}px`,
          height: `${Math.round(m.height * scale) - 3}px`,
        });
        if (on && st.window !== "default") {
          const full = st.window !== "windowed";
          const w = full ? 1 : st.width / 100;
          const hh = full ? 1 : st.height / 100;
          const [fx, fy] = full ? [0, 0] : placeIn(st.position, w, hh);
          const win = h("span", { class: `lk-screen-win${st.window === "fullscreen" ? " full" : ""}` });
          Object.assign(win.style, { left: `${fx * 100}%`, top: `${fy * 100}%`, width: `${w * 100}%`, height: `${hh * 100}%` });
          b.append(win);
        }
        b.onclick = () => this.set([["startup.monitor", m.index]]);
        map.append(b);
      }
    } else map.append(h("span", { class: "lk-desc" }, "Écrans en cours de lecture…"));
    const posGrid = h(
      "div",
      { class: "lk-posgrid", role: "group", "aria-label": "Position" },
      ...POSITIONS.map((p) => {
        const b = h("button", { type: "button", class: `lk-pos${st.position === p ? " on" : ""}`, title: p, "aria-pressed": String(st.position === p) });
        b.onclick = () => this.set([["startup.position", p]]);
        return b;
      }),
    );
    const sizing =
      st.window === "windowed"
        ? h(
            "div",
            { class: "lk-split" },
            h(
              "div",
              { class: "lk-tuning" },
              this.slider("Largeur", st.width, 20, 100, 5, "%", () => {}, (x) => this.set([["startup.width", x]])),
              this.slider("Hauteur", st.height, 20, 100, 5, "%", () => {}, (x) => this.set([["startup.height", x]])),
            ),
            h("div", { class: "lk-tuning" }, h("span", { class: "lk-label" }, "Place sur l'écran"), posGrid),
          )
        : null;
    const layouts = cfg.layouts;
    const startSection = this.section(
      "Démarrage",
      h(
        "div",
        { class: "lk-chips" },
        chip(autostart, autostart ? "Lancer avec Windows : oui" : "Lancer avec Windows : non", () => this.set([["general.launch_at_startup", !autostart]]), true),
        chip(st.only_at_boot, st.only_at_boot ? "Seulement au démarrage de Windows" : "À chaque lancement", () => this.set([["startup.only_at_boot", !st.only_at_boot]]), true),
      ),
      h("span", { class: "lk-label" }, "Fenêtre"),
      h("div", { class: "lk-chips" }, ...START_WINDOWS.map(([id, name]) => chip(st.window === id, name, () => this.set([["startup.window", id]])))),
      st.window === "default" ? h("p", { class: "lk-note soft" }, "Par défaut : taille d'origine, au centre de l'écran principal.") : null,
      h("span", { class: "lk-label" }, "Écran (★ principal)"),
      map,
      sizing,
      h("span", { class: "lk-label" }, "Au lancement, ouvrir"),
      h(
        "div",
        { class: "lk-chips" },
        chip(!st.layout, "La session précédente", () => this.set([["startup.layout", ""]]), true),
        ...layouts.map((l) => chip(st.layout === l.id, l.name || l.id, () => this.set([["startup.layout", l.id]]), true)),
      ),
      h(
        "div",
        { class: "lk-wp-row" },
        (() => {
          const b = h("button", { type: "button", class: "lk-btn accent" }, "Enregistrer les espaces actuels…");
          b.onclick = () => {
            this.close();
            void this.host.saveLayoutDialog();
          };
          return b;
        })(),
        (() => {
          const b = h("button", { type: "button", class: "lk-btn" }, "Modifier les dispositions…");
          b.onclick = () => {
            this.page = "layouts";
            if (st.layout) this.editor.select(st.layout);
            this.render();
          };
          return b;
        })(),
        (() => {
          const b = h("button", { type: "button", class: "lk-btn" }, "Essayer la fenêtre maintenant");
          b.onclick = () => void this.host.applyWindowNow();
          return b;
        })(),
      ),
      h("p", { class: "lk-note soft" }, "Arrangez vos fenêtres (divisions, groupes, plusieurs espaces), lancez dans chacune ce que vous voulez — aefetch, aematrix, aeclock… — puis « Enregistrer les espaces actuels » : tout se rouvrira ainsi."),
    );

    // ----------------------------------------------------------- accent
    const theme = this.host.currentTheme();
    const term = theme.terminal;
    const accentNow = (cfg.appearance.accent || "").toLowerCase();
    const swatches: [string, string][] = [
      ["", `Thème (${theme.ui.accent})`],
      [term.magenta, "Violet"],
      [term.blue, "Bleu"],
      [term.cyan, "Cyan"],
      [term.green, "Vert"],
      [term.yellow, "Jaune"],
      [term.red, "Rouge"],
      [term.bright_magenta, "Rose"],
      [term.bright_blue, "Bleu clair"],
    ];
    const seen = new Set<string>();
    const accentChips = swatches
      .map(([c, name]) => [(c || "").toLowerCase(), name] as [string, string])
      .filter(([c]) => c === "" || (/^#[0-9a-f]{6}$/.test(c) && !seen.has(c) && seen.add(c)))
      .map(([c, name]) => {
        const on = accentNow === c;
        const dot = h("span", { class: "lk-dot", "aria-hidden": "true" });
        dot.style.background = c || theme.ui.accent;
        const b = h("button", { type: "button", class: `lk-chip${on ? " on" : ""}`, "aria-pressed": String(on), title: c || theme.ui.accent }, dot, name);
        b.onclick = () => this.set([["accent", c]]);
        return b;
      });
    const picker = h("input", { type: "color", class: "lk-color", "aria-label": "Autre couleur d'accent", title: "Autre couleur…" }) as HTMLInputElement;
    picker.value = /^#[0-9a-f]{6}$/.test(accentNow) ? accentNow : (theme.ui.accent.length === 7 ? theme.ui.accent : "#cba6f7");
    picker.onchange = () => this.set([["accent", picker.value.toLowerCase()]]);
    const accentSection = this.section(
      "Couleur d'accent",
      h("div", { class: "lk-chips" }, ...accentChips, h("label", { class: "lk-chip lk-chip-color" }, picker, "Autre…")),
      h("span", { class: "lk-desc" }, "En-têtes, onglets, bordure active, prompt et commandes ae*. « Thème » reprend la couleur du thème choisi."),
    );

    const settings = h(
      "div",
      { class: "lk-settings" },
      startSection,
      this.section("Mode", modes),
      accentSection,
      this.section("Fenêtres", styles),
      arrangementSection,
      h("div", { class: "lk-split" }, this.section("Effet de fond", effects, micaNote), this.section("Réglages", tuning)),
      wallpaper,
      topbar,
      this.section("Ligne de commande", prompts, moreBtn),
      h("div", { class: "lk-split" }, animations, visual),
      comfort,
    );

    // ------------------------------------------------------------- résumé
    const styleName = STYLES.find(([id]) => id === v.style)?.[1] ?? v.style;
    const eff = EFFECTS.find(([id]) => id === v.effect);
    const promptName = [...PROMPTS, ...MORE_PROMPTS].find(([id]) => id === v.prompt)?.[1] ?? v.prompt;
    const rows: [string, string][] = [
      ["Mode", MODES.find((m) => m.id === v.mode)!.name],
      ["Fenêtres", styleName],
      ["Opacité", `${v.opacity} %`],
      ["Effet de fond", eff ? `${eff[1]} — ${eff[2]}` : v.effect],
      ["Coins", `${v.radius} px`],
      ["Écart", `${v.gap} px`],
      ["Ligne de commande", promptName],
      ["Disposition", ARRANGEMENTS.find(([id]) => id === arr)?.[1] ?? arr],
      ["Fond d'écran", file ?? "aucun"],
      ["Démarrage", `${START_WINDOWS.find(([id]) => id === st.window)?.[1] ?? st.window}, écran ${st.monitor}${st.layout ? ` · ${layouts.find((l) => l.id === st.layout)?.name ?? st.layout}` : ""}`],
    ];
    const summary = h("dl", { class: "lk-summary" }, ...rows.flatMap(([k, val]) => [h("dt", {}, k), h("dd", {}, val)]));

    const reset = h("button", { type: "button", class: "lk-btn" }, "Revenir à l'ouverture");
    reset.onclick = () => {
      const s = this.atOpen!;
      void this.host
        .setLooks([
          ["mode", s.mode],
          ["window.style", s.style],
          ["window.effect", s.effect],
          ["window.opacity", s.opacity / 100],
          ["window.radius", s.radius],
          ["window.gap", s.gap],
          ["prompt.style", s.prompt],
          ["topbar.style", s.topbar],
        ])
        .then(() => this.refresh());
    };
    const pages = h(
      "div",
      { class: "lk-pages", role: "tablist" },
      ...(
        [
          ["settings", "Réglages"],
          ["layouts", "Dispositions"],
          ["rules", "Règles"],
        ] as const
      ).map(([id, label]) => {
        const b = h("button", { type: "button", class: `lk-page${this.page === id ? " on" : ""}`, role: "tab", "aria-selected": String(this.page === id) }, label);
        b.onclick = () => {
          this.page = id;
          this.render();
        };
        return b;
      }),
    );
    const close = h("button", { type: "button", class: "lk-close", "aria-label": "Fermer (Échap)" });
    close.innerHTML = '<svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="M2 2l8 8M10 2l-8 8"/></svg>';
    close.onclick = () => this.close();

    const panel = h(
      "section",
      { class: "lk-panel", role: "dialog", "aria-modal": "true", "aria-label": "Apparence" },
      h("header", { class: "lk-head" }, h("h2", {}, "Apparence"), pages, h("span", { class: "lk-sub" }, "Chaque choix s'applique tout de suite"), h("span", { class: "lk-flex" }), reset, close),
      h(
        "div",
        { class: "lk-body" },
        settings,
        h(
          "aside",
          { class: "lk-side" },
          h("h3", { class: "lk-h" }, "Aperçu"),
          preview,
          h("h3", { class: "lk-h" }, "Vos choix"),
          summary,
          h("span", { class: "lk-flex" }),
          h("p", { class: "lk-foot" }, "Enregistré dans appearance.toml. Ctrl+Shift+A rouvre ce panneau, Échap le ferme."),
        ),
      ),
    );
    ov.replaceChildren(panel);
    settings.scrollTop = this.scrollTop;
    if (this.page === "layouts") {
      // Page « Dispositions » : l'éditeur prend tout le corps du panneau.
      const body = panel.querySelector(".lk-body");
      if (body) {
        const host = h("div", { class: "lk-body le-host" });
        body.replaceWith(host);
        this.editor.render(host);
      }
      panel.querySelector(".lk-sub")!.textContent = "Fenêtres, divisions et commandes de chaque disposition";
      reset.hidden = true;
    } else if (this.page === "rules") {
      // Page « Règles » : effets automatiques selon l'hôte SSH, la commande, le dossier…
      const body = panel.querySelector(".lk-body");
      if (body) {
        const host = h("div", { class: "lk-body le-host" });
        body.replaceWith(host);
        this.rulesEditor.render(host);
      }
      panel.querySelector(".lk-sub")!.textContent = "Bordure, voile, étiquette, thème… selon l'hôte SSH, la commande ou le dossier";
      reset.hidden = true;
    }
  }
}
