// Miroir des structures sérialisées par le backend Rust.

export interface UiColors {
  background: string;
  surface: string;
  surface_alt: string;
  border: string;
  text: string;
  muted: string;
  accent: string;
  danger: string;
  success: string;
  warning: string;
}

export interface TerminalColors {
  foreground: string;
  background: string;
  cursor: string;
  cursor_text: string;
  selection: string;
  black: string;
  red: string;
  green: string;
  yellow: string;
  blue: string;
  magenta: string;
  cyan: string;
  white: string;
  bright_black: string;
  bright_red: string;
  bright_green: string;
  bright_yellow: string;
  bright_blue: string;
  bright_magenta: string;
  bright_cyan: string;
  bright_white: string;
}

export interface Theme {
  id: string;
  name: string;
  variant: "dark" | "light";
  ui: UiColors;
  terminal: TerminalColors;
  builtin: boolean;
}

export type StatusItem = "profile" | "cwd" | "exit" | "size" | "pid";

export interface Config {
  main: {
    general: { default_profile: string; scrollback: number; confirm_close: boolean; copy_on_select: boolean; launch_at_startup: boolean };
    topbar: { enabled: boolean; show_profile: boolean };
    statusbar: { enabled: boolean; items: StatusItem[] };
  };
  appearance: {
    theme: string;
    accent: string;
    font: { family: string; size: number; line_height: number; weight: string; weight_bold: string };
    cursor: { style: "block" | "bar" | "underline"; blink: boolean };
    window: { opacity: number; effect: string; padding: number; radius: number; border_width: number; gap: number };
  };
  animations: { enabled: boolean; duration_ms: number };
  keybindings: { keys: string; action: string }[];
  profiles: { auto_detect: boolean };
  themes: Record<string, Theme>;
}

export interface Profile {
  id: string;
  name: string;
  kind: string;
  command: string;
  args: string[];
  cwd: string | null;
  theme: string | null;
  font_size: number | null;
  detected: boolean;
}

export interface ConfigError {
  file: string;
  message: string;
}

export interface Snapshot {
  config: Config;
  profiles: Profile[];
  default_profile: string | null;
}

export interface StatePayload {
  snapshot: Snapshot;
  errors: ConfigError[];
  config_dir: string;
  root_dir: string;
  actions: { id: string; title: string }[];
  platform: string;
  version: string;
  windows_build: number | null;
}

export interface SpawnResult {
  id: number;
  pid: number | null;
  profile: Profile;
}
