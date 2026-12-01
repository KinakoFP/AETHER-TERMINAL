// Règles de fenêtres (rules.toml), façon « windowrule » de Hyprland :
// fonctions pures de correspondance et de calcul des effets.

import type { WindowRule } from "./types";

/** Ce que l'on sait d'une fenêtre à un instant donné. */
export interface PaneFacts {
  profile: string | null;
  cwd: string | null;
  /** Commande en cours d'exécution (null : au prompt). */
  command: string | null;
  title: string;
  /** Hôte SSH (profil SSH ou commande `ssh` en cours). */
  ssh: string | null;
}

export interface RuleEffects {
  border: string | null;
  tint: string | null;
  label: string | null;
  theme: string | null;
  opacity: number | null;
  font_size: number | null;
  confirm_close: boolean;
  notify: boolean;
  /** Noms des règles appliquées (infobulle de l'étiquette). */
  names: string[];
}

export const NO_EFFECTS: RuleEffects = {
  border: null,
  tint: null,
  label: null,
  theme: null,
  opacity: null,
  font_size: null,
  confirm_close: false,
  notify: false,
  names: [],
};

const cache = new Map<string, RegExp | null>();

/** Expression régulière sans casse ; invalide : cherchée telle quelle. */
export function matches(pattern: string, value: string | null): boolean {
  if (value == null) return false;
  let re = cache.get(pattern);
  if (re === undefined) {
    try {
      re = new RegExp(pattern, "i");
    } catch {
      re = null;
    }
    cache.set(pattern, re);
  }
  return re ? re.test(value) : value.toLowerCase().includes(pattern.toLowerCase());
}

/** Options de ssh qui prennent une valeur (« -p 22 »). */
const SSH_OPTS_WITH_VALUE = new Set("BbcDEeFIiJLlmOoPpQRSWw".split("").map((c) => `-${c}`));

/** Hôte d'une commande ssh (« ssh -p 2222 moi@srv-prod » → « moi@srv-prod »). */
export function sshHostOf(args: string[]): string | null {
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    if (SSH_OPTS_WITH_VALUE.has(a)) i++;
    else if (!a.startsWith("-")) return a;
  }
  return null;
}

/** Hôte SSH d'une ligne de commande (« ssh srv », « TERM=x ssh srv ls »), sinon null. */
export function sshHostOfCommand(command: string | null): string | null {
  if (!command) return null;
  const words = command.trim().split(/\s+/);
  const i = words.findIndex((w) => /(^|[\\/])ssh(\.exe)?$/i.test(w));
  if (i < 0 || words.slice(0, i).some((w) => !w.includes("="))) return null;
  return sshHostOf(words.slice(i + 1));
}

export function ruleMatches(r: WindowRule, f: PaneFacts): boolean {
  if (!r.enabled) return false;
  const conds: [string | null, string | null][] = [
    [r.profile, f.profile],
    [r.cwd, f.cwd],
    [r.command, f.command],
    [r.title, f.title],
    [r.ssh, f.ssh],
  ];
  const set = conds.filter(([p]) => p != null && p.trim() !== "");
  return set.length > 0 && set.every(([p, v]) => matches(p!.trim(), v));
}

/** Effets des règles qui correspondent ; la dernière l'emporte. */
export function ruleEffects(rules: WindowRule[], f: PaneFacts): RuleEffects {
  const out: RuleEffects = { ...NO_EFFECTS, names: [] };
  rules.forEach((r, i) => {
    if (!ruleMatches(r, f)) return;
    out.names.push(r.name || `règle ${i + 1}`);
    if (r.border) out.border = r.border;
    if (r.tint) out.tint = r.tint;
    if (r.label) out.label = r.label;
    if (r.theme) out.theme = r.theme;
    if (r.opacity != null) out.opacity = r.opacity;
    if (r.font_size != null) out.font_size = r.font_size;
    if (r.confirm_close != null) out.confirm_close = r.confirm_close;
    if (r.notify != null) out.notify = r.notify;
  });
  return out;
}

export function emptyRule(): WindowRule {
  return {
    name: "",
    enabled: true,
    profile: null,
    cwd: null,
    command: null,
    title: null,
    ssh: null,
    border: null,
    tint: null,
    label: null,
    theme: null,
    opacity: null,
    font_size: null,
    confirm_close: null,
    notify: null,
  };
}
