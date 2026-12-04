// Studio de thème : éditeur graphique de tous les réglages d'un thème, avec
// aperçu exact de la ligne de commande (rendu par le moteur Rust).

import { parseAnsi, splitRight } from "./ansi";
import * as ipc from "./ipc";
import type { Config, PathStyle, PromptStyle, Segment, Theme, WindowEffect, WindowStyle } from "./types";
import { contrast, effectiveEffect, effectiveOpacity, effectiveStyle, MIN_TEXT_CONTRAST, rgba, solidHex } from "./theme";
import { confirmDialog, h, toast } from "./ui";
import { themeFromImage } from "./wallpaper";

type Section = "fond" | "texte" | "prompt" | "curseur" | "palette" | "interface" | "police" | "fenetres" | "effets";

/**
 * Réglages d'apparence (appearance.toml / main.toml) modifiés dans le Studio.
 * Ils s'appliquent en direct pendant l'édition et sont écrits à « Appliquer ».
 */
export interface StudioLook {
  family: string;
  size: number;
  line_height: number;
  weight: string;
  cursor_style: "block" | "bar" | "underline";
  blink: boolean;
  opacity: number;
  effect: WindowEffect;
  style: WindowStyle;
  radius: number;
  gap: number;
  padding: number;
  border_width: number;
  crt: "off" | "subtle" | "strong";
  trail: boolean;
  gpu: boolean;
  /** Retirer l'image de fond d'Aether pour voir le bureau à travers. */
  clear_background: boolean;
}

const FONTS: [string, string][] = [
  ["Cascadia Code, JetBrains Mono, Consolas, monospace", "Cascadia Code"],
  ["JetBrains Mono, Cascadia Code, Consolas, monospace", "JetBrains Mono"],
  ["Fira Code, Cascadia Code, Consolas, monospace", "Fira Code"],
  ["Consolas, monospace", "Consolas"],
  ["Lucida Console, Consolas, monospace", "Lucida Console"],
  ["Courier New, monospace", "Courier New"],
];
const WEIGHTS: [string, string][] = [["300", "Léger"], ["normal", "Normal"], ["500", "Moyen"], ["600", "Demi-gras"], ["bold", "Gras"]];
const WINDOW_STYLES: [WindowStyle, string][] = [["glass", "Verre"], ["brackets", "Crochets"], ["outline", "Trait"], ["neon", "Néon"], ["frost", "Givre"], ["solid", "Opaque"]];
const LOOK_EFFECTS: [WindowEffect, string][] = [["none", "Aucun"], ["acrylic", "Acrylique"], ["blur", "Flou"], ["mica", "Mica (opaque)"]];

const SECTIONS: { id: Section; label: string; hint: string }[] = [
  { id: "fond", label: "Fond & fenêtre", hint: "Couleur du fond et du texte, opacité, effet de fenêtre Windows." },
  { id: "texte", label: "Texte & syntaxe", hint: "Chaque partie de la ligne tapée a sa couleur : commande, argument, option, chaîne, commande inconnue." },
  { id: "prompt", label: "Ligne de commande", hint: "Forme du prompt, symbole, éléments affichés et leurs couleurs." },
  { id: "curseur", label: "Curseur & sélection", hint: "Couleurs du curseur et de la sélection. Forme et clignotement : appearance.toml." },
  { id: "palette", label: "Palette ANSI", hint: "Les 16 couleurs utilisées par les programmes (ls, git, htop…)." },
  { id: "interface", label: "Interface", hint: "Couleurs des barres, onglets, menus et de l'accent." },
  { id: "police", label: "Police", hint: "Famille, taille, interligne et graisse du texte du terminal." },
  { id: "fenetres", label: "Fenêtres", hint: "Style des panneaux, transparence, flou, coins, écarts et bordures." },
  { id: "effets", label: "Effets & rendu", hint: "Écran cathodique, traînée du curseur et rendu par la carte graphique." },
];

const STYLES: [PromptStyle, string][] = [
  ["twoline", "Deux lignes"],
  ["powerline", "Powerline"],
  ["pills", "Pastilles"],
  ["minimal", "Minimal"],
  ["brackets", "Crochets"],
  ["breadcrumb", "Fil d'Ariane"],
  ["box", "Cadre"],
  ["badge", "Badge"],
  ["classic", "Classique"],
  ["capsule", "Capsule"],
  ["slant", "Biseau"],
  ["hairline", "Trait fin"],
  ["ghost", "Fantôme"],
  ["rail", "Rail"],
  ["tags", "Étiquettes"],
];

const SYMBOLS = ["❯", "λ", "$", "→", "›", "▶", "➜", "∴", "#"];

const SEGMENTS: [Segment, string][] = [
  ["user", "Utilisateur"],
  ["host", "Machine"],
  ["git", "Branche git"],
  ["time", "Heure"],
  ["duration", "Durée"],
  ["shell", "Shell"],
  ["status", "Code d'erreur"],
];

const PATHS: [PathStyle, string][] = [
  ["full", "Complet"],
  ["short", "Abrégé"],
  ["name", "Dossier seul"],
];

const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));

export function slug(name: string): string {
  return (
    name
      .normalize("NFD")
      .replace(/[̀-ͯ]/g, "")
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 48) || "mon-theme"
  );
}

/** Lecture / écriture d'un champ par chemin pointé ("syntax.command"). */
function getPath(obj: unknown, path: string): unknown {
  return path.split(".").reduce<unknown>((o, k) => (o as Record<string, unknown> | undefined)?.[k], obj);
}
function setPath(obj: unknown, path: string, value: unknown): void {
  const keys = path.split(".");
  const last = keys.pop()!;
  const target = keys.reduce<Record<string, unknown>>((o, k) => o[k] as Record<string, unknown>, obj as Record<string, unknown>);
  target[last] = value;
}

interface StudioHost {
  /** La vraie configuration (pas l'essai en cours). */
  config(): Config;
  /** Essai en direct sur toutes les fenêtres ; null, null : revenir à la vraie configuration. */
  preview(theme: Theme | null, look: StudioLook | null): void;
}

function lookFrom(cfg: Config, theme: Theme): StudioLook {
  const a = cfg.appearance;
  const effect = effectiveEffect(cfg, theme) as WindowEffect;
  return {
    family: a.font.family,
    size: a.font.size,
    line_height: a.font.line_height,
    weight: String(a.font.weight),
    cursor_style: a.cursor.style,
    blink: a.cursor.blink,
    opacity: Math.round(effectiveOpacity(cfg, theme) * 100) / 100,
    effect,
    style: effectiveStyle(cfg) as WindowStyle,
    radius: a.window.radius,
    gap: a.window.gap,
    padding: a.window.padding,
    border_width: a.window.border_width,
    crt: a.effects?.crt ?? "off",
    trail: a.effects?.cursor_trail ?? false,
    gpu: cfg.main.general.gpu ?? true,
    clear_background: false,
  };
}

/** Couleurs de saisie et du prompt recalculées depuis la palette et l'accent. */
function deriveColors(d: Theme): void {
  const t = d.terminal;
  d.syntax = { command: t.green, argument: t.foreground, flag: t.yellow, string: t.cyan, unknown: t.red, variable: t.magenta, comment: t.bright_black, operator: t.foreground, number: t.yellow };
  d.prompt.colors = { user: t.magenta, host: t.cyan, path: t.blue, git: t.green, time: t.bright_black, shell: d.ui.accent, symbol: d.ui.accent, symbol_error: t.red, connector: t.bright_black, segment_text: solidHex(t.background) ?? "#1e1e2e" };
}

export class Studio {
  private overlay: HTMLDivElement | null = null;
  private draft!: Theme;
  /** Vérifications de lisibilité des lignes de couleur affichées. */
  private checks: (() => void)[] = [];
  private baseId = "";
  private section: Section = "texte";
  private dirty = false;
  private nameInput!: HTMLInputElement;
  private controls!: HTMLDivElement;
  private preview!: HTMLDivElement;
  private nav!: HTMLDivElement;
  private label!: HTMLSpanElement;
  private previewTimer: number | undefined;
  private previewSeq = 0;
  private look!: StudioLook;
  private liveTimer: number | undefined;
  private wall!: HTMLDivElement;
  private wallUrl: string | null = null;

  constructor(private host: StudioHost) {}

  get open(): boolean {
    return this.overlay != null;
  }

  show(baseId?: string): void {
    this.close(true);
    const cfg = this.host.config();
    this.load(baseId ?? cfg.appearance.theme);

    this.nameInput = h("input", { class: "studio-name", "aria-label": "Nom du thème", spellcheck: "false" });
    this.nameInput.value = this.draft.builtin ? `${this.draft.name} perso` : this.draft.name;
    this.label = h("span", { class: "studio-sub" });
    const reset = h("button", { class: "btn" }, "Réinitialiser");
    const save = h("button", { class: "btn" }, "Enregistrer");
    const apply = h("button", { class: "btn primary" }, "Enregistrer et appliquer");
    const close = h("button", { class: "icon-btn", title: "Fermer (Échap)", "aria-label": "Fermer le Studio" }, "✕");
    const desk = h("button", { class: "btn", title: "Prendre les couleurs du fond d'écran du bureau et le laisser voir à travers les fenêtres" }, "Adapter au fond d'écran");
    desk.onclick = () => void this.adaptToDesktop();
    const dock = h("button", { class: "btn", title: "Ranger le Studio à droite pour voir l'essai sur tes vraies fenêtres", "aria-pressed": "false" }, "Voir mes fenêtres");
    dock.onclick = () => {
      const on = !this.overlay?.classList.contains("docked");
      this.overlay?.classList.toggle("docked", on);
      dock.setAttribute("aria-pressed", String(on));
      dock.textContent = on ? "Agrandir le Studio" : "Voir mes fenêtres";
    };
    reset.onclick = () => this.selectBase(this.baseId, true);
    save.onclick = () => void this.save(false);
    apply.onclick = () => void this.save(true);
    close.onclick = () => void this.requestClose();

    this.nav = h("div", { class: "studio-nav" });
    this.controls = h("div", { class: "studio-controls" });
    this.preview = h("div", { class: "studio-preview-body" });

    const top = h(
      "div",
      { class: "studio-top" },
      h("div", { class: "studio-title" }, h("span", { class: "studio-h" }, "Studio de thème"), this.nameInput, this.label),
      h("div", { class: "studio-actions" }, desk, dock, reset, save, apply, close),
    );
    const previewCol = h(
      "div",
      { class: "studio-preview" },
      h("div", { class: "studio-caption" }, h("span", {}, "Aperçu exact"), h("span", { class: "muted" }, "rendu par le moteur de prompt")),
      (this.wall = h("div", { class: "studio-wall" }, h("span", { class: "blob b1" }), h("span", { class: "blob b2" }), h("span", { class: "blob b3" }), this.preview)),
      h("div", { class: "studio-caption" }, h("span", { class: "muted" }, "Toutes tes fenêtres montrent l'essai en direct ; Échap sans enregistrer les remet comme avant.")),
    );
    const box = h("div", { class: "studio" }, top, h("div", { class: "studio-body" }, this.nav, this.controls, previewCol));
    this.overlay = h("div", { class: "overlay studio-overlay" }, box);
    this.overlay.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        void this.requestClose();
      }
    });
    document.body.append(this.overlay);
    this.renderAll();
    this.nameInput.focus();
  }

  private load(id: string): void {
    const cfg = this.host.config();
    const t = cfg.themes[id] ?? Object.values(cfg.themes)[0];
    this.baseId = t.id;
    this.draft = clone(t);
    this.look = lookFrom(cfg, t);
    this.dirty = false;
  }

  private async selectBase(id: string, force = false): Promise<void> {
    if (this.dirty && !force) {
      const ok = await confirmDialog("Changer de base ?", "Vos modifications non enregistrées seront perdues.", "Changer");
      if (!ok) return;
    }
    this.load(id);
    this.nameInput.value = this.draft.builtin ? `${this.draft.name} perso` : this.draft.name;
    this.renderAll();
  }

  private async requestClose(): Promise<void> {
    if (this.dirty) {
      const ok = await confirmDialog("Fermer le Studio ?", "Vos modifications non enregistrées seront perdues.", "Fermer");
      if (!ok) return;
    }
    this.close();
  }

  close(silent = false): void {
    clearTimeout(this.previewTimer);
    clearTimeout(this.liveTimer);
    if (this.overlay) this.host.preview(null, null);
    if (this.wallUrl) URL.revokeObjectURL(this.wallUrl);
    this.wallUrl = null;
    this.overlay?.remove();
    this.overlay = null;
    if (!silent) document.dispatchEvent(new CustomEvent("aether:overlay-closed"));
  }

  private touch(): void {
    this.dirty = true;
    this.updateLabel();
    this.schedulePreview();
    this.scheduleLive();
  }

  /** Essai en direct sur les vraies fenêtres (un peu retardé : les curseurs envoient beaucoup d'événements). */
  private scheduleLive(): void {
    clearTimeout(this.liveTimer);
    this.liveTimer = window.setTimeout(() => {
      if (this.overlay) this.host.preview(clone(this.draft), { ...this.look });
    }, 120);
  }

  // ------------------------------------------------------- fond d'écran

  /** Couleurs tirées du fond d'écran du bureau ; fenêtres rendues transparentes pour le voir. */
  private async adaptToDesktop(): Promise<void> {
    let bytes: Uint8Array;
    try {
      bytes = await ipc.desktopWallpaper();
    } catch (e) {
      toast(String(e), "error", 5000);
      return;
    }
    const url = URL.createObjectURL(new Blob([bytes as BlobPart]));
    const img = new Image();
    img.src = url;
    try {
      await img.decode();
    } catch {
      URL.revokeObjectURL(url);
      toast("Image du bureau illisible (format non pris en charge).", "error", 4000);
      return;
    }
    const size = 96;
    const canvas = document.createElement("canvas");
    const scale = Math.min(1, size / Math.max(img.naturalWidth, img.naturalHeight));
    canvas.width = Math.max(1, Math.round(img.naturalWidth * scale));
    canvas.height = Math.max(1, Math.round(img.naturalHeight * scale));
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) return;
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    const made = themeFromImage(ctx.getImageData(0, 0, canvas.width, canvas.height).data, this.draft);
    const d = this.draft;
    d.ui = made.ui;
    d.terminal = made.terminal;
    d.variant = made.variant;
    deriveColors(d);
    // Voir le bureau : pas d'image d'Aether par-dessus, fond translucide, pas de Mica (opaque).
    this.look.clear_background = true;
    if (this.look.opacity > 0.8) this.look.opacity = 0.7;
    if (this.look.effect === "mica") this.look.effect = "none";
    if (this.wallUrl) URL.revokeObjectURL(this.wallUrl);
    this.wallUrl = url;
    this.wall.style.backgroundImage = `url("${url}")`;
    this.wall.classList.add("photo");
    if (!this.nameInput.value.trim() || this.draft.builtin) this.nameInput.value = "Fond d'écran";
    this.touch();
    this.renderAll();
    toast("Couleurs du fond d'écran appliquées en essai. « Enregistrer et appliquer » pour les garder.", "info", 4000);
  }

  private updateLabel(): void {
    const base = this.host.config().themes[this.baseId];
    this.label.textContent = `basé sur ${base?.name ?? this.baseId}${this.dirty ? " · modifié" : ""}`;
  }

  private renderAll(): void {
    this.updateLabel();
    this.renderNav();
    this.renderControls();
    this.schedulePreview(0);
  }

  // ------------------------------------------------------------- navigation

  private renderNav(): void {
    const cfg = this.host.config();
    const bases = Object.values(cfg.themes).sort((a, b) => Number(!a.prompt?.style) - Number(!b.prompt?.style) || a.name.localeCompare(b.name));
    const baseButtons = bases.map((t) => {
      const b = h("button", { class: `studio-nav-item${t.id === this.baseId ? " active" : ""}` }, h("span", { class: "dot" }), t.name + (t.builtin ? "" : " · perso"));
      (b.firstChild as HTMLElement).style.background = t.ui.accent;
      b.onclick = () => void this.selectBase(t.id);
      return b;
    });
    const sectionButtons = SECTIONS.map((s) => {
      const b = h("button", { class: `studio-nav-item${s.id === this.section ? " active" : ""}` }, s.label);
      b.onclick = () => {
        this.section = s.id;
        this.renderNav();
        this.renderControls();
      };
      return b;
    });
    const tool = (label: string, run: () => void) => {
      const b = h("button", { class: "studio-nav-item" }, label);
      b.onclick = () => {
        run();
        this.touch();
        this.renderControls();
      };
      return b;
    };
    const d = this.draft;
    const tools = [
      tool("Interface ← couleurs du terminal", () => {
        const t = d.terminal;
        Object.assign(d.ui, { background: solidHex(t.background) ?? d.ui.background, text: t.foreground, border: t.bright_black, danger: t.red, success: t.green, warning: t.yellow });
      }),
      tool("Saisie et prompt ← palette", () => deriveColors(d)),
      tool("Accent partout (prompt, curseur)", () => {
        d.prompt.colors.shell = d.ui.accent;
        d.prompt.colors.symbol = d.ui.accent;
        d.terminal.cursor = d.ui.accent;
      }),
    ];
    this.nav.replaceChildren(
      h("div", { class: "studio-nav-group" }, h("span", { class: "studio-kicker" }, "Réglages"), ...sectionButtons),
      h("div", { class: "studio-nav-group" }, h("span", { class: "studio-kicker" }, "Outils"), ...tools),
      h("div", { class: "studio-nav-group" }, h("span", { class: "studio-kicker" }, "Partir d'un thème"), ...baseButtons),
    );
  }

  // --------------------------------------------------------------- contrôles

  private colorRow(path: string, label: string, sample = ""): HTMLElement {
    const value = (getPath(this.draft, path) as string | null) ?? "#000000";
    const input = h("input", { type: "color", "aria-label": label });
    // Le sélecteur ne connaît que #rrggbb : « #fff » ou « #rrggbbaa » s'y affichaient en noir.
    input.value = solidHex(value) ?? "#000000";
    const code = h("code", {}, value);
    const sampleEl = h("span", { class: "studio-sample" }, sample);
    sampleEl.style.color = value;
    // Texte et curseur : avertir tout de suite s'ils ne se liront pas sur le fond.
    const watched = path === "terminal.foreground" || path === "terminal.cursor" || path === "terminal.background";
    const warn = h("span", { class: "studio-warn", role: "status" });
    const check = () => {
      if (!watched) return;
      const bg = solidHex(this.draft.terminal.background) ?? "#000000";
      const fg = solidHex(this.draft.terminal.foreground) ?? bg;
      const cur = solidHex(this.draft.terminal.cursor) ?? bg;
      const low = path === "terminal.cursor" ? contrast(cur, bg) < 1.8 : contrast(fg, bg) < MIN_TEXT_CONTRAST;
      warn.textContent = low ? (path === "terminal.cursor" ? "⚠ curseur invisible sur ce fond" : "⚠ texte illisible sur ce fond : Aether le remplacera par un texte lisible") : "";
    };
    check();
    this.checks.push(check);
    input.oninput = () => {
      setPath(this.draft, path, input.value);
      code.textContent = input.value;
      sampleEl.style.color = input.value;
      for (const c of this.checks) c();
      this.touch();
    };
    return h("label", { class: "studio-row" }, h("span", { class: "studio-row-label" }, h("span", {}, label), sample ? sampleEl : null, warn), h("span", { class: "studio-row-value" }, code, input));
  }

  private pills<T>(label: string, options: [T, string][], current: T, set: (v: T) => void): HTMLElement {
    const buttons = options.map(([value, text]) => {
      const b = h("button", { class: `pill${value === current ? " on" : ""}`, "aria-pressed": String(value === current) }, text);
      b.onclick = () => {
        set(value);
        this.touch();
        this.renderControls();
      };
      return b;
    });
    return h("div", { class: "studio-field" }, h("span", { class: "studio-field-label" }, label), h("div", { class: "pills" }, ...buttons));
  }

  private toggle(label: string, hint: string, on: boolean, set: (v: boolean) => void): HTMLElement {
    const b = h("button", { class: "studio-toggle", "aria-pressed": String(on) }, h("span", { class: "studio-row-label" }, h("span", {}, label), hint ? h("span", { class: "studio-hint" }, hint) : null), h("span", { class: `switch${on ? " on" : ""}` }, h("span", {})));
    b.onclick = () => {
      set(!on);
      this.touch();
      this.renderControls();
    };
    return b;
  }

  private range(label: string, min: number, max: number, step: number, value: number, fmt: (v: number) => string, set: (v: number) => void): HTMLElement {
    const input = h("input", { type: "range", min: String(min), max: String(max), step: String(step), "aria-label": label });
    input.value = String(value);
    const out = h("span", { class: "studio-range-value" }, fmt(value));
    input.oninput = () => {
      const v = Number(input.value);
      out.textContent = fmt(v);
      set(v);
      this.touch();
    };
    return h("label", { class: "studio-range" }, h("span", { class: "studio-range-head" }, h("span", {}, label), out), input);
  }

  private renderControls(): void {
    this.checks = [];
    const d = this.draft;
    const sec = SECTIONS.find((s) => s.id === this.section)!;
    const items: HTMLElement[] = [h("div", { class: "studio-section-head" }, h("h2", {}, sec.label), h("p", {}, sec.hint))];
    const cfg = this.host.config();

    if (this.section === "fond") {
      items.push(this.colorRow("terminal.background", "Couleur du fond"));
      items.push(this.colorRow("terminal.foreground", "Couleur du texte", "texte courant"));
      const L = this.look;
      const deskBtn = h("button", { class: "btn primary" }, "Adapter au fond d'écran du bureau");
      deskBtn.onclick = () => void this.adaptToDesktop();
      items.push(h("div", { class: "studio-field" }, deskBtn, h("p", { class: "studio-note" }, "Prend toutes les couleurs dans ton fond d'écran Windows, retire l'image d'Aether et rend les fenêtres translucides pour voir le bureau derrière.")));
      items.push(this.range("Opacité du fond", 0.05, 1, 0.01, L.opacity, (v) => `${Math.round(v * 100)} %`, (v) => (L.opacity = v)));
      items.push(this.pills("Effet de fenêtre (Windows)", LOOK_EFFECTS, L.effect, (v) => (L.effect = v)));
      items.push(h("p", { class: "studio-note" }, "Mica est opaque : la transparence ne se voit pas avec lui. Acrylique et Flou floutent le bureau derrière."));
      if (cfg.appearance.background.image) {
        items.push(this.toggle("Voir le bureau (retirer l'image d'Aether)", "L'image de fond d'Aether cache le bureau", L.clear_background, (v) => (L.clear_background = v)));
      }
      items.push(this.pills("Variante", [["dark", "Sombre"], ["light", "Clair"]] as ["dark" | "light", string][], d.variant, (v) => (d.variant = v)));
    }

    if (this.section === "texte") {
      const same = d.syntax.argument === "command";
      items.push(
        this.toggle("L'argument prend la couleur de la commande", "open . : le « . » suit la couleur de « open »", same, (v) => {
          d.syntax.argument = v ? "command" : d.syntax.command === d.terminal.foreground ? d.terminal.yellow : d.terminal.foreground;
        }),
      );
      items.push(this.colorRow("syntax.command", "Commande exécutable", "open  git  cargo"));
      if (same) items.push(h("div", { class: "studio-row locked" }, h("span", { class: "studio-row-label" }, h("span", {}, "Argument")), h("span", { class: "studio-hint" }, "= couleur de la commande")));
      else items.push(this.colorRow("syntax.argument", "Argument", ".  commit  build"));
      items.push(this.colorRow("syntax.flag", "Option", "-m  --release"));
      items.push(this.colorRow("syntax.string", "Chaîne entre guillemets", '"fix: ConPTY"'));
      items.push(this.colorRow("syntax.unknown", "Commande introuvable / erreur", "opne"));
      items.push(this.colorRow("syntax.variable", "Variable", "$env:PATH"));
      items.push(this.colorRow("syntax.comment", "Commentaire", "# note"));
      items.push(this.colorRow("syntax.operator", "Opérateur", "|  >  &&"));
      items.push(this.colorRow("syntax.number", "Nombre", "42"));
      items.push(h("p", { class: "studio-note" }, "PowerShell : couleurs appliquées par PSReadLine. Zsh : via zsh-syntax-highlighting. Fish : natif. Bash ne colore pas la saisie."));
    }

    if (this.section === "prompt") {
      const p = d.prompt;
      items.push(this.pills("Forme", STYLES, p.style ?? "twoline", (v) => (p.style = v)));
      const symInput = h("input", { class: "studio-symbol", maxlength: "4", "aria-label": "Symbole personnalisé" });
      symInput.value = p.symbol ?? "❯";
      symInput.oninput = () => {
        if (symInput.value.trim()) {
          p.symbol = symInput.value;
          this.touch();
        }
      };
      const symButtons = SYMBOLS.map((s) => {
        const b = h("button", { class: `pill mono${s === p.symbol ? " on" : ""}` }, s);
        b.onclick = () => {
          p.symbol = s;
          this.touch();
          this.renderControls();
        };
        return b;
      });
      items.push(h("div", { class: "studio-field" }, h("span", { class: "studio-field-label" }, "Symbole"), h("div", { class: "pills" }, ...symButtons, symInput)));
      const segs = new Set(p.segments ?? []);
      const segButtons = SEGMENTS.map(([s, label]) => {
        const on = segs.has(s);
        const b = h("button", { class: `pill${on ? " on" : ""}`, "aria-pressed": String(on) }, label);
        b.onclick = () => {
          if (on) segs.delete(s);
          else segs.add(s);
          p.segments = ["path", ...SEGMENTS.map(([k]) => k).filter((k) => segs.has(k))] as Segment[];
          this.touch();
          this.renderControls();
        };
        return b;
      });
      items.push(h("div", { class: "studio-field" }, h("span", { class: "studio-field-label" }, "Éléments affichés (le dossier l'est toujours)"), h("div", { class: "pills" }, ...segButtons)));
      items.push(this.pills("Chemin du dossier", PATHS, p.path_style ?? "short", (v) => (p.path_style = v)));
      items.push(this.toggle("Prompt transitoire", "Les commandes validées se réduisent au symbole", p.transient ?? true, (v) => (p.transient = v)));
      items.push(this.colorRow("prompt.colors.path", "Dossier courant", "~/dev/projterm"));
      items.push(this.colorRow("prompt.colors.user", "Utilisateur", "kinako"));
      items.push(this.colorRow("prompt.colors.host", "Machine", "kin"));
      items.push(this.colorRow("prompt.colors.git", "Branche git", "main"));
      items.push(this.colorRow("prompt.colors.time", "Heure et durée", "14:32"));
      items.push(this.colorRow("prompt.colors.shell", "Shell", "pwsh"));
      items.push(this.colorRow("prompt.colors.symbol", "Symbole", p.symbol ?? "❯"));
      items.push(this.colorRow("prompt.colors.symbol_error", "Symbole après une erreur", p.symbol ?? "❯"));
      items.push(this.colorRow("prompt.colors.connector", "Liaisons (╭─, in, on, [ ])", "╭─ in on"));
      items.push(this.colorRow("prompt.colors.segment_text", "Texte sur les segments colorés", "KINAKO"));
    }

    if (this.section === "curseur") {
      const L = this.look;
      items.push(this.pills("Forme", [["bar", "Barre"], ["block", "Bloc"], ["underline", "Souligné"]] as ["bar" | "block" | "underline", string][], L.cursor_style, (v) => (L.cursor_style = v)));
      items.push(this.toggle("Clignotement", "", L.blink, (v) => (L.blink = v)));
      items.push(this.colorRow("terminal.cursor", "Curseur"));
      items.push(this.colorRow("terminal.cursor_text", "Texte sous le curseur"));
      items.push(this.colorRow("terminal.selection", "Sélection"));
    }

    if (this.section === "palette") {
      const names: [string, string][] = [
        ["black", "Noir"],
        ["red", "Rouge"],
        ["green", "Vert"],
        ["yellow", "Jaune"],
        ["blue", "Bleu"],
        ["magenta", "Magenta"],
        ["cyan", "Cyan"],
        ["white", "Blanc"],
      ];
      for (const [k, label] of names) items.push(this.colorRow(`terminal.${k}`, label));
      for (const [k, label] of names) items.push(this.colorRow(`terminal.bright_${k}`, `${label} vif`));
    }

    if (this.section === "interface") {
      const rows: [string, string][] = [
        ["accent", "Accent"],
        ["background", "Fond de la fenêtre"],
        ["surface", "Surfaces (menus, palette)"],
        ["surface_alt", "Onglet actif"],
        ["border", "Bordures"],
        ["text", "Texte"],
        ["muted", "Texte secondaire"],
        ["danger", "Erreur"],
        ["success", "Succès"],
        ["warning", "Avertissement"],
      ];
      for (const [k, label] of rows) items.push(this.colorRow(`ui.${k}`, label));
    }

    if (this.section === "police") {
      const L = this.look;
      const known = FONTS.some(([f]) => f === L.family);
      items.push(this.pills("Famille", known ? FONTS : [...FONTS, [L.family, "Actuelle"] as [string, string]], L.family, (v) => (L.family = v)));
      const custom = h("input", { class: "studio-name", "aria-label": "Autre police", spellcheck: "false", placeholder: "Autre police installée (ex. Hack Nerd Font)" });
      custom.onchange = () => {
        const f = custom.value.trim().replace(/["\\]/g, "");
        if (!f) return;
        L.family = `${f}, Consolas, monospace`;
        this.touch();
        this.renderControls();
      };
      items.push(h("div", { class: "studio-field" }, h("span", { class: "studio-field-label" }, "Autre police installée sur le PC"), custom));
      items.push(this.range("Taille", 8, 32, 0.5, L.size, (v) => `${v} px`, (v) => (L.size = v)));
      items.push(this.range("Interligne", 0.9, 2, 0.05, L.line_height, (v) => v.toFixed(2), (v) => (L.line_height = v)));
      items.push(this.pills("Graisse", WEIGHTS, L.weight, (v) => (L.weight = v)));
    }

    if (this.section === "fenetres") {
      const L = this.look;
      items.push(this.pills("Style des panneaux", WINDOW_STYLES, L.style, (v) => (L.style = v)));
      items.push(this.range("Opacité", 0.05, 1, 0.01, L.opacity, (v) => `${Math.round(v * 100)} %`, (v) => (L.opacity = v)));
      items.push(this.pills("Effet de fond", LOOK_EFFECTS, L.effect, (v) => (L.effect = v)));
      items.push(this.range("Coins arrondis", 0, 32, 1, L.radius, (v) => `${v} px`, (v) => (L.radius = v)));
      items.push(this.range("Écart entre fenêtres", 0, 32, 1, L.gap, (v) => `${v} px`, (v) => (L.gap = v)));
      items.push(this.range("Marge intérieure", 0, 32, 1, L.padding, (v) => `${v} px`, (v) => (L.padding = v)));
      items.push(this.range("Épaisseur de la bordure", 0, 8, 1, L.border_width, (v) => `${v} px`, (v) => (L.border_width = v)));
    }

    if (this.section === "effets") {
      const L = this.look;
      items.push(this.pills("Écran cathodique (CRT)", [["off", "Aucun"], ["subtle", "Discret"], ["strong", "Rétro"]] as ["off" | "subtle" | "strong", string][], L.crt, (v) => (L.crt = v)));
      items.push(this.toggle("Traînée du curseur", "Le curseur laisse une traînée quand il saute", L.trail, (v) => (L.trail = v)));
      items.push(this.toggle("Rendu par la carte graphique (GPU)", "À couper si le texte s'affiche en blocs illisibles", L.gpu, (v) => (L.gpu = v)));
    }
    this.controls.replaceChildren(...items);
  }

  // ------------------------------------------------------------------ aperçu

  private schedulePreview(delay = 60): void {
    clearTimeout(this.previewTimer);
    this.previewTimer = window.setTimeout(() => void this.renderPreview(), delay);
  }

  private line(...parts: (Node | string)[]): HTMLDivElement {
    return h("div", { class: "pl" }, ...parts);
  }

  private span(text: string, color: string | null, extra = ""): HTMLSpanElement {
    const s = h("span", extra ? { class: extra } : {}, text);
    if (color) s.style.color = color;
    return s;
  }

  private ansiLine(ansi: string): HTMLDivElement {
    const { left, right } = splitRight(ansi);
    const div = this.line(...parseAnsi(left).map((sp) => this.styled(sp)));
    if (right) {
      const r = h("span", { class: "pr" }, ...parseAnsi(right).map((sp) => this.styled(sp)));
      div.append(r);
    }
    return div;
  }

  private styled(sp: { text: string; fg: string | null; bg: string | null; bold: boolean }): HTMLSpanElement {
    const s = h("span", {}, sp.text);
    if (sp.fg) s.style.color = sp.fg;
    if (sp.bg) s.style.background = sp.bg;
    if (sp.bold) s.style.fontWeight = "700";
    return s;
  }

  private async renderPreview(): Promise<void> {
    if (!this.overlay) return;
    const seq = ++this.previewSeq;
    const d = this.draft;
    let rendered: string;
    try {
      rendered = await ipc.previewPrompt(d, 58);
    } catch (e) {
      this.preview.replaceChildren(h("div", { class: "pl" }, `Aperçu indisponible : ${e}`));
      return;
    }
    if (seq !== this.previewSeq) return;
    const [short, full] = rendered.split("\u0000");
    const s = d.syntax;
    const fgc = d.terminal.foreground;
    const cmd = s.command ?? fgc;
    const arg = s.argument === "command" ? cmd : (s.argument ?? fgc);
    const muted = s.comment ?? d.terminal.bright_black;
    const transient = () => parseAnsi(short).map((sp) => this.styled(sp));

    const lines: HTMLElement[] = [
      this.line(...transient(), this.span("open", cmd, "b"), " ", this.span(".", arg)),
      this.line(this.span("Ouverture de ~/dev/projterm dans l'Explorateur…", muted)),
      this.line(...transient(), this.span("git", cmd, "b"), " ", this.span("commit", arg), " ", this.span("-m", s.flag), " ", this.span('"fix: ConPTY"', s.string)),
      this.line(this.span("[main 4f2c1a9] fix: ConPTY", muted)),
      this.line(...transient(), this.span("opne", s.unknown, "b wavy"), " ", this.span(".", arg)),
      this.line(this.span("opne : commande introuvable", s.unknown)),
      this.line(...transient(), this.span("ls", cmd, "b")),
      this.line(this.span("app/  crates/  docs/", d.terminal.blue, "b"), "  ", this.span("Cargo.toml  README.md", fgc)),
      h("div", { class: "pgap" }),
    ];
    const fullLines = full.split("\n");
    fullLines.forEach((l, i) => {
      const div = this.ansiLine(l);
      if (i === fullLines.length - 1) {
        div.append(this.span("cargo", cmd, "b"), " ", this.span("build", arg), " ", this.span("--release", s.flag));
        const cur = h("span", { class: "pcursor" });
        cur.style.background = d.terminal.cursor;
        div.append(cur);
      }
      lines.push(div);
    });
    const t = d.terminal;
    const pal = [t.black, t.red, t.green, t.yellow, t.blue, t.magenta, t.cyan, t.white, t.bright_black, t.bright_red, t.bright_green, t.bright_yellow, t.bright_blue, t.bright_magenta, t.bright_cyan, t.bright_white];
    const palette = h("div", { class: "ppalette" }, ...pal.map((c) => {
      const sw = h("span", {});
      sw.style.background = c;
      return sw;
    }));
    lines.push(h("div", { class: "pgap" }), palette);

    const opacity = this.look.opacity;
    this.preview.style.background = rgba(solidHex(t.background) ?? "#1e1e2e", opacity);
    this.preview.style.fontFamily = this.look.family;
    this.preview.style.fontWeight = this.look.weight;
    this.preview.style.borderRadius = `${this.look.radius}px`;
    this.preview.style.color = fgc;
    this.preview.style.borderColor = d.ui.border;
    this.preview.replaceChildren(...lines);
  }

  // ------------------------------------------------------------- enregistrer

  /** Réglages d'apparence à écrire (seulement ceux qui ont changé). */
  private lookEntries(): [string, ipc.LookValue][] {
    const cfg = this.host.config();
    const before = lookFrom(cfg, cfg.themes[cfg.appearance.theme] ?? this.draft);
    const L = this.look;
    const map: [keyof StudioLook, string][] = [
      ["family", "font.family"], ["size", "font.size"], ["line_height", "font.line_height"], ["weight", "font.weight"],
      ["cursor_style", "cursor.style"], ["blink", "cursor.blink"],
      ["opacity", "window.opacity"], ["effect", "window.effect"], ["style", "window.style"], ["radius", "window.radius"], ["gap", "window.gap"], ["padding", "window.padding"], ["border_width", "window.border_width"],
      ["crt", "effects.crt"], ["trail", "effects.cursor_trail"], ["gpu", "general.gpu"],
    ];
    const out: [string, ipc.LookValue][] = map.filter(([k]) => L[k] !== before[k]).map(([k, key]) => [key, L[k] as ipc.LookValue]);
    // Le thème porte désormais son accent : l'accent forcé d'appearance.toml le cacherait.
    if (cfg.appearance.accent) out.push(["accent", ""]);
    if (L.clear_background && cfg.appearance.background.image) out.push(["background.image", ""]);
    return out;
  }

  private async save(apply: boolean): Promise<void> {
    const name = this.nameInput.value.trim();
    if (!name) {
      toast("Donnez un nom au thème.", "error");
      this.nameInput.focus();
      return;
    }
    const cfg = this.host.config();
    let id = slug(name);
    const existing = cfg.themes[id];
    if (existing?.builtin) id = `${id}-perso`;
    if (cfg.themes[id] && !cfg.themes[id].builtin && id !== this.draft.id) {
      const ok = await confirmDialog("Remplacer ce thème ?", `Un thème perso « ${cfg.themes[id].name} » existe déjà. L'ancien fichier sera sauvegardé dans backups/.`, "Remplacer");
      if (!ok) return;
    }
    const theme: Theme = { ...clone(this.draft), id, name, builtin: false };
    try {
      const entries = apply ? this.lookEntries() : [];
      if (entries.length) await ipc.setAppearance(entries);
      const path = await ipc.saveTheme(theme, apply);
      this.dirty = false;
      this.draft = theme;
      this.baseId = id;
      toast(apply ? `Thème « ${name} » enregistré et appliqué` : `Enregistré : ${path}`, "success", 3000);
      if (apply) {
        // La configuration rechargée remplace déjà l'essai : rien à annuler.
        this.overlay?.remove();
        this.overlay = null;
        this.close();
      } else {
        this.updateLabel();
        window.setTimeout(() => this.open && this.renderNav(), 400);
      }
    } catch (e) {
      toast(String(e), "error", 5000);
    }
  }
}
