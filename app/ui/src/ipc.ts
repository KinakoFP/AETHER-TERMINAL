// Appels vers le backend Rust. Toute la logique système (processus, fichiers)
// reste côté Rust ; l'interface n'a aucune permission de fichiers ni de shell.

import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ConfigError, MonitorInfo, SpawnResult, StatePayload, Theme, WindowRule } from "./types";

export const getState = () => invoke<StatePayload>("get_state");
export const reloadConfig = () => invoke<void>("reload_config");
export const setTheme = (theme: string) => invoke<string | null>("set_theme", { theme });
export type LookValue = string | number | boolean;

/** Change des réglages d'apparence (appearance.toml / main.toml) en une fois ; la config est rechargée. */
export const setAppearance = (entries: [string, LookValue][]) => invoke<void>("set_appearance", { entries });
export const openConfigDir = () => invoke<void>("open_config_dir");

/** Thème sans le champ calculé `builtin` (refusé par le schéma Rust). */
function forRust(theme: Theme): Omit<Theme, "builtin"> {
  const { builtin: _ignored, ...rest } = theme;
  return rest;
}

export const previewPrompt = (theme: Theme, columns: number, failed = false) =>
  invoke<string>("preview_prompt", { theme: forRust(theme), columns, failed });
export const saveTheme = (theme: Theme, apply: boolean) => invoke<string>("save_theme", { theme: forRust(theme), apply });

export function spawnSession(
  profileId: string | null,
  cols: number,
  rows: number,
  cwd: string | null,
  onOutput: (data: Uint8Array | string) => void,
  command: string | null = null,
): Promise<SpawnResult> {
  const channel = new Channel<unknown>();
  channel.onmessage = (msg) => {
    if (msg instanceof ArrayBuffer) onOutput(new Uint8Array(msg));
    else if (msg instanceof Uint8Array) onOutput(msg);
    else if (Array.isArray(msg)) onOutput(Uint8Array.from(msg as number[]));
    else if (typeof msg === "string") onOutput(msg);
  };
  return invoke<SpawnResult>("spawn_session", { profileId, cols, rows, cwd, command, onOutput: channel });
}

export const writeSession = (id: number, data: string) => invoke<void>("write_session", { id, data });
export const writeSessionBinary = (id: number, data: number[]) => invoke<void>("write_session_binary", { id, data });
export const resizeSession = (id: number, cols: number, rows: number) => invoke<void>("resize_session", { id, cols, rows });
export const killSession = (id: number) => invoke<void>("kill_session", { id });

// Session, liens, fond d'écran, notifications.
export const saveSession = (data: string) => invoke<void>("save_session", { data });
export const loadSession = () => invoke<string | null>("load_session");
export const resolvePaths = (cwd: string | null, candidates: string[]) => invoke<(string | null)[]>("resolve_paths", { cwd, candidates });
export const openUrl = (url: string) => invoke<void>("open_url", { url });
export const openPath = (path: string, line: number | null, col: number | null) => invoke<void>("open_path", { path, line, col });
export const pickWallpaper = () => invoke<string | null>("pick_wallpaper");
export const notify = (title: string, body: string) => invoke<void>("notify", { title, body });

/** Image de fond en octets (vide s'il n'y en a pas). */
export async function wallpaper(): Promise<Uint8Array> {
  const r = await invoke<ArrayBuffer | number[]>("wallpaper");
  return r instanceof ArrayBuffer ? new Uint8Array(r) : Uint8Array.from(r);
}

/** Fond d'écran du bureau Windows, en octets (« Adapter au fond d'écran »). */
export async function desktopWallpaper(): Promise<Uint8Array> {
  const r = await invoke<ArrayBuffer | number[]>("desktop_wallpaper");
  return r instanceof ArrayBuffer ? new Uint8Array(r) : Uint8Array.from(r);
}

// Démarrage : écrans, placement de la fenêtre, dispositions enregistrées.
export const listMonitors = () => invoke<MonitorInfo[]>("list_monitors");
export const applyWindowNow = () => invoke<void>("apply_window_now");
export interface SavedWorkspace {
  name: string;
  grid: string[];
  columns: number[];
  rows: number[];
  cells: Record<string, { command: string | null; cwd: string | null; profile: string | null }>;
}
export const saveLayout = (id: string, name: string, workspaces: SavedWorkspace[], startup: boolean, replace: string | null = null) =>
  invoke<void>("save_layout", { id, name, workspaces, startup, replace });
export const deleteLayout = (id: string) => invoke<void>("delete_layout", { id });
export const saveRules = (rules: WindowRule[]) => invoke<void>("save_rules", { rules });
export const historyCommands = () => invoke<{ command: string; cwd: string }[]>("history_commands");

export const onSessionExit = (cb: (p: { id: number; code: number | null }) => void): Promise<UnlistenFn> =>
  listen<{ id: number; code: number | null }>("session-exit", (e) => cb(e.payload));
export const onConfigChanged = (cb: (p: StatePayload) => void): Promise<UnlistenFn> =>
  listen<StatePayload>("config-changed", (e) => cb(e.payload));
export const onConfigError = (cb: (errs: ConfigError[]) => void): Promise<UnlistenFn> =>
  listen<ConfigError[]>("config-error", (e) => cb(e.payload));
export const onProfilesChanged = (cb: (p: StatePayload) => void): Promise<UnlistenFn> =>
  listen<StatePayload>("profiles-changed", (e) => cb(e.payload));
