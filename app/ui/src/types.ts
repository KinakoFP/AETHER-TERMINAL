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

export interface SyntaxColors {
  command: string | null;
  argument: string | null; // "command" = même couleur que la commande
  flag: string | null;
  string: string | null;
  unknown: string | null;
  variable: string | null;
  comment: string | null;
  operator: string | null;
  number: string | null;
}

export type PromptStyle =
  | "twoline" | "powerline" | "pills" | "minimal" | "brackets" | "breadcrumb" | "box" | "badge" | "classic"
  | "capsule" | "slant" | "hairline" | "ghost" | "rail" | "tags";
export type Segment = "user" | "host" | "path" | "git" | "time" | "duration" | "shell" | "status";
export type PathStyle = "full" | "short" | "name";

export interface PromptColors {
  user: string | null;
  host: string | null;
  path: string | null;
  git: string | null;
  time: string | null;
  shell: string | null;
  symbol: string | null;
  symbol_error: string | null;
  connector: string | null;
  segment_text: string | null;
}

export interface PromptDef {
  style: PromptStyle | null;
  symbol: string | null;
  segments: Segment[] | null;
  transient: boolean | null;
  path_style: PathStyle | null;
  colors: PromptColors;
}

export type WindowEffect = "none" | "mica" | "acrylic" | "blur";
export type WindowStyle = "glass" | "brackets" | "solid" | "neon" | "frost" | "outline";

export interface Theme {
  id: string;
  name: string;
  variant: "dark" | "light";
  ui: UiColors;
  terminal: TerminalColors;
  syntax: SyntaxColors;
  prompt: PromptDef;
  window: { opacity: number | null; effect: WindowEffect | null };
  builtin: boolean;
}

export type StatusItem = "profile" | "cwd" | "exit" | "size" | "pid";

export type Arrangement = "dwindle" | "master" | "columns";

export interface LayoutDef {
  id: string;
  name: string;
  arrangement: Arrangement | null;
  cwd: string | null;
  pane: { profile: string | null; cwd: string | null; command: string | null }[];
}

export interface Config {
  main: {
    general: {
      default_profile: string;
      scrollback: number;
      confirm_close: boolean;
      copy_on_select: boolean;
      launch_at_startup: boolean;
      images: boolean;
    };
    topbar: { enabled: boolean; show_profile: boolean; style: "tabs" | "pills" };
    statusbar: { enabled: boolean; items: StatusItem[] };
    session: { restore: boolean };
    notifications: { long_command: number; when_focused: boolean };
    editor: { command: string; args: string[] };
  };
  appearance: {
    mode: "classic" | "tiling";
    theme: string;
    accent: string;
    font: { family: string; size: number; line_height: number; weight: string; weight_bold: string };
    cursor: { style: "block" | "bar" | "underline"; blink: boolean };
    window: {
      /** null : celle du thème. */
      opacity: number | null;
      /** null : celui du thème. */
      effect: WindowEffect | null;
      padding: number;
      radius: number;
      border_width: number;
      gap: number;
      style: WindowStyle;
      focus: "accent" | "glow" | "none";
      inactive_dim: number;
      corner_marks: boolean;
      frame_opacity: number | null;
    };
    prompt: { style: PromptStyle | null };
    tiling: { layout: Arrangement; master_ratio: number };
    background: { image: string; blur: number; dim: number; fit: "cover" | "contain" | "center" | "tile" };
  };
  animations: {
    enabled: boolean;
    duration_ms: number;
    windows: "pop" | "slide" | "fade" | "none";
    workspaces: "slide" | "fade" | "none";
  };
  keybindings: { keys: string; action: string }[];
  profiles: { auto_detect: boolean; ssh_detect: boolean };
  layouts: LayoutDef[];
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
  reconnect: boolean;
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
