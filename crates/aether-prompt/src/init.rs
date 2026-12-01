//! Scripts d'intégration générés pour chaque shell (`aether-prompt init <shell>`).
//!
//! Ils installent : le prompt du thème (recalculé à chaque commande, donc un
//! changement de thème s'applique au prompt suivant), les séquences OSC lues
//! par la barre d'état (dossier courant, code de sortie), la coloration de la
//! ligne tapée quand le shell le permet, et le prompt transitoire.

use crate::ansi::{rgb, Shell};
use aether_config::Theme;
use std::hash::{Hash, Hasher};

/// Ce dont le script a besoin hors du thème.
#[derive(Default)]
pub struct InitOptions {
    /// Chemin absolu de `aether-prompt`.
    pub bin: String,
    /// Chemin de `aefetch` si le plugin est activé au démarrage.
    pub fetch: Option<String>,
    /// Plugins à brancher dans le shell.
    pub plugins: PluginInit,
}

/// Plugins activés dans plugins.toml, avec le chemin de leur binaire.
#[derive(Default)]
pub struct PluginInit {
    /// `aejump` et le nom de la commande de saut (`j`).
    pub jump: Option<(String, String)>,
    /// `aefind` et ses raccourcis (fichiers, historique, dossiers), `""` = aucun.
    pub find: Option<(String, [String; 3])>,
    /// `aefm` (aussi appelé `aefiles`).
    pub files: Option<String>,
    /// Autosuggestion, avec la couleur du texte suggéré.
    pub suggest: Option<String>,
    /// `aehist` et son raccourci (celui de l'historique, Ctrl+R par défaut).
    pub hist: Option<(String, String)>,
}

/// `ctrl+t` / `alt+c` dans la notation de chaque shell.
fn chord(shell: Shell, c: &str) -> Option<String> {
    let (m, k) = c.split_once('+')?;
    Some(match (shell, m) {
        (Shell::Pwsh, "ctrl") => format!("Ctrl+{k}"),
        (Shell::Pwsh, "alt") => format!("Alt+{k}"),
        (Shell::Bash, "ctrl") => format!("\\C-{k}"),
        (Shell::Bash, "alt") => format!("\\e{k}"),
        (Shell::Zsh, "ctrl") => format!("^{}", k.to_ascii_uppercase()),
        (Shell::Zsh, "alt") => format!("^[{k}"),
        (Shell::Fish, "ctrl") => format!("\\c{k}"),
        (Shell::Fish, "alt") => format!("\\e{k}"),
        _ => return None,
    })
}

fn shell_path(p: &str, shell: Shell) -> String {
    if shell == Shell::Bash && cfg!(windows) {
        sh_quote(&to_msys_path(p))
    } else if shell == Shell::Pwsh {
        ps_quote(p)
    } else {
        sh_quote(p)
    }
}

/// Fonctions et raccourcis des plugins pour un shell.
pub fn plugins(shell: Shell, p: &PluginInit) -> String {
    let mut out = String::new();
    let q = |path: &str| shell_path(path, shell);
    match shell {
        Shell::Pwsh => {
            if p.jump.is_some() || p.find.is_some() || p.files.is_some() || p.hist.is_some() {
                out.push_str(PWSH_PLUGIN_HELPER);
            }
            if let Some((bin, cmd)) = &p.jump {
                out.push_str(&format!(
                    "function global:{cmd} {{ $p = __AetherPlugin {b} (@('query') + $args); if ($p) {{ Set-Location -LiteralPath $p }} }}\n\
                     function global:{cmd}i {{ $p = __AetherPlugin {b} (@('pick') + $args); if ($p) {{ Set-Location -LiteralPath $p }} }}\n",
                    b = q(bin)
                ));
            }
            if let Some(f) = &p.files {
                out.push_str(&format!("function global:aefm {{ $d = __AetherPlugin {} $args; if ($d) {{ Set-Location -LiteralPath $d }} }}\nSet-Alias -Name aefiles -Value aefm -Scope Global\n", q(f)));
            }
            if let Some((bin, keys)) = &p.find {
                out.push_str("if (Get-Module -Name PSReadLine) {\n");
                let bodies = [PWSH_FIND_FILES, PWSH_FIND_HISTORY, PWSH_FIND_DIRS];
                let names = ["AetherFindFiles", "AetherFindHistory", "AetherFindDirs"];
                for i in 0..3 {
                    if let Some(k) = chord(shell, &keys[i]) {
                        out.push_str(&format!(
                            "  Set-PSReadLineKeyHandler -Chord '{k}' -BriefDescription {} -ScriptBlock {{\n{}  }}\n",
                            names[i],
                            bodies[i].replace("{FIND}", &q(bin))
                        ));
                    }
                }
                out.push_str("}\n");
            }
            if let Some((bin, key)) = &p.hist {
                if let Some(k) = chord(shell, key) {
                    out.push_str(&format!(
                        "if (Get-Module -Name PSReadLine) {{\n  Set-PSReadLineKeyHandler -Chord '{k}' -BriefDescription AetherHist -ScriptBlock {{\n{}  }}\n}}\n",
                        PWSH_HIST.replace("{HIST}", &q(bin))
                    ));
                }
            }
            if let Some(color) = &p.suggest {
                out.push_str(&format!(
                    "if (Get-Module -Name PSReadLine) {{\n  try {{ Set-PSReadLineOption -PredictionSource History -PredictionViewStyle InlineView -ErrorAction Stop }} catch {{}}\n  try {{ Set-PSReadLineOption -Colors @{{ InlinePrediction = \"$([char]27)[{}m\" }} -ErrorAction Stop }} catch {{}}\n}}\n",
                    esc_seq(color)
                ));
            }
        }
        Shell::Bash => {
            if let Some((bin, cmd)) = &p.jump {
                out.push_str(&format!(
                    "__aether_jump={b}\n{cmd}() {{ local p; p=\"$(\"$__aether_jump\" query \"$@\")\" && [ -n \"$p\" ] && cd -- \"$p\"; }}\n{cmd}i() {{ local p; p=\"$(\"$__aether_jump\" pick \"$@\")\" && [ -n \"$p\" ] && cd -- \"$p\"; }}\n",
                    b = q(bin)
                ));
            }
            if let Some(f) = &p.files {
                out.push_str(&format!("__aether_files={}\naefm() {{ local d; d=\"$(\"$__aether_files\" \"$@\")\" && [ -n \"$d\" ] && cd -- \"$d\"; }}\naefiles() {{ aefm \"$@\"; }}\n", q(f)));
            }
            if let Some((bin, keys)) = &p.find {
                out.push_str(&format!("__aether_find={}\n{BASH_FIND}", q(bin)));
                let funcs = ["__aether_find_files", "__aether_find_history", "__aether_find_dirs"];
                for i in 0..3 {
                    if let Some(k) = chord(shell, &keys[i]) {
                        out.push_str(&format!("bind -x '\"{k}\": {}'\n", funcs[i]));
                    }
                }
            }
            if let Some((bin, key)) = &p.hist {
                if let Some(k) = chord(shell, key) {
                    out.push_str(&format!("__aether_hist={}\n{BASH_HIST}bind -x '\"{k}\": __aether_hist'\n", q(bin)));
                }
            }
            if p.suggest.is_some() {
                // Bash ne sait pas afficher de suggestion grisée : Aether la dessine
                // lui-même, à partir de la fin du prompt que marque OSC 133;B.
                out.push_str("__aether_mark='\\[\\e]133;B\\a\\]'\n");
            }
        }
        Shell::Zsh => {
            if let Some((bin, cmd)) = &p.jump {
                out.push_str(&format!(
                    "typeset -g __aether_jump={b}\n{cmd}() {{ local p; p=\"$(\"$__aether_jump\" query \"$@\")\" && [[ -n $p ]] && cd -- \"$p\"; }}\n{cmd}i() {{ local p; p=\"$(\"$__aether_jump\" pick \"$@\")\" && [[ -n $p ]] && cd -- \"$p\"; }}\n",
                    b = q(bin)
                ));
            }
            if let Some(f) = &p.files {
                out.push_str(&format!("typeset -g __aether_files={}\naefm() {{ local d; d=\"$(\"$__aether_files\" \"$@\")\" && [[ -n $d ]] && cd -- \"$d\"; }}\naefiles() {{ aefm \"$@\"; }}\n", q(f)));
            }
            if let Some((bin, keys)) = &p.find {
                out.push_str(&format!("typeset -g __aether_find={}\n{ZSH_FIND}", q(bin)));
                let funcs = ["__aether_find_files", "__aether_find_history", "__aether_find_dirs"];
                for i in 0..3 {
                    if let Some(k) = chord(shell, &keys[i]) {
                        out.push_str(&format!("bindkey '{k}' {}\n", funcs[i]));
                    }
                }
            }
            if let Some((bin, key)) = &p.hist {
                if let Some(k) = chord(shell, key) {
                    out.push_str(&format!("typeset -g __aether_hist={}\n{ZSH_HIST}bindkey '{k}' __aether_hist\n", q(bin)));
                }
            }
            if let Some(color) = &p.suggest {
                out.push_str(&ZSH_SUGGEST.replace("{COLOR}", color));
            }
        }
        Shell::Fish => {
            if let Some((bin, cmd)) = &p.jump {
                out.push_str(&format!(
                    "set -g __aether_jump {b}\nfunction {cmd}; set -l p ($__aether_jump query $argv); and test -n \"$p\"; and cd -- $p; end\nfunction {cmd}i; set -l p ($__aether_jump pick $argv); and test -n \"$p\"; and cd -- $p; end\n",
                    b = q(bin)
                ));
            }
            if let Some(f) = &p.files {
                out.push_str(&format!("set -g __aether_files {}\nfunction aefm; set -l d ($__aether_files $argv); and test -n \"$d\"; and cd -- $d; end\nfunction aefiles; aefm $argv; end\n", q(f)));
            }
            if let Some((bin, keys)) = &p.find {
                out.push_str(&format!("set -g __aether_find {}\n{FISH_FIND}", q(bin)));
                let funcs = ["__aether_find_files", "__aether_find_history", "__aether_find_dirs"];
                for i in 0..3 {
                    if let Some(k) = chord(shell, &keys[i]) {
                        out.push_str(&format!("bind {k} {}\n", funcs[i]));
                    }
                }
            }
            if let Some((bin, key)) = &p.hist {
                if let Some(k) = chord(shell, key) {
                    out.push_str(&format!("set -g __aether_hist {}\n{FISH_HIST}bind {k} __aether_hist\n", q(bin)));
                }
            }
            if let Some(color) = &p.suggest {
                out.push_str(&format!("set -g fish_color_autosuggestion {}\n", color.trim_start_matches('#')));
            }
        }
        Shell::Plain => {}
    }
    out
}

const PWSH_PLUGIN_HELPER: &str = r#"function global:__AetherPlugin([string]$Exe, [string[]]$ArgList) {
  $previous = [Console]::OutputEncoding
  try {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
    $out = & $Exe @ArgList
    if ($LASTEXITCODE -ne 0) { return '' }
    return ($out -join "`n")
  } finally {
    [Console]::OutputEncoding = $previous
  }
}
"#;

const PWSH_FIND_FILES: &str = r#"    $p = __AetherPlugin {FIND} @('files')
    if ($p) {
      if ($p -match "[\s'``$]") { $p = "'" + ($p -replace "'", "''") + "'" }
      [Microsoft.PowerShell.PSConsoleReadLine]::Insert($p)
    }
    [Microsoft.PowerShell.PSConsoleReadLine]::InvokePrompt()
"#;

const PWSH_FIND_HISTORY: &str = r#"    $line = $null
    $cursor = $null
    [Microsoft.PowerShell.PSConsoleReadLine]::GetBufferState([ref]$line, [ref]$cursor)
    $c = __AetherPlugin {FIND} @('history', '--shell', 'pwsh', '--query', "$line")
    if ($c) {
      [Microsoft.PowerShell.PSConsoleReadLine]::RevertLine()
      [Microsoft.PowerShell.PSConsoleReadLine]::Insert($c)
    }
    [Microsoft.PowerShell.PSConsoleReadLine]::InvokePrompt()
"#;

const PWSH_FIND_DIRS: &str = r#"    $d = __AetherPlugin {FIND} @('dirs')
    if ($d) {
      Set-Location -LiteralPath $d
      [Microsoft.PowerShell.PSConsoleReadLine]::RevertLine()
    }
    [Microsoft.PowerShell.PSConsoleReadLine]::InvokePrompt()
"#;

const PWSH_HIST: &str = r#"    $line = $null
    $cursor = $null
    [Microsoft.PowerShell.PSConsoleReadLine]::GetBufferState([ref]$line, [ref]$cursor)
    $c = __AetherPlugin {HIST} @('--shell', 'pwsh', '--query', "$line")
    if ($c) {
      [Microsoft.PowerShell.PSConsoleReadLine]::RevertLine()
      [Microsoft.PowerShell.PSConsoleReadLine]::Insert($c)
    }
    [Microsoft.PowerShell.PSConsoleReadLine]::InvokePrompt()
"#;

const BASH_HIST: &str = r#"__aether_hist() {
  local c
  c="$("$__aether_hist" --shell bash --query "$READLINE_LINE")" || return
  READLINE_LINE=$c
  READLINE_POINT=${#c}
}
"#;

const ZSH_HIST: &str = r#"__aether_hist() {
  local c
  c="$("$__aether_hist" --shell zsh --query "$BUFFER" </dev/tty)"
  [[ -n $c ]] && { BUFFER=$c; CURSOR=$#BUFFER; }
  zle reset-prompt
}
zle -N __aether_hist
"#;

const FISH_HIST: &str = r#"function __aether_hist
    set -l c ($__aether_hist --shell fish --query (commandline))
    and commandline -r -- (string join \n -- $c)
    commandline -f repaint
end
"#;

const BASH_FIND: &str = r#"__aether_find_files() {
  local p
  p="$("$__aether_find" files)" || return
  p=$(printf '%q' "$p")
  READLINE_LINE="${READLINE_LINE:0:$READLINE_POINT}$p${READLINE_LINE:$READLINE_POINT}"
  READLINE_POINT=$((READLINE_POINT + ${#p}))
}
__aether_find_history() {
  local c
  c="$(HISTTIMEFORMAT= builtin history | sed -E 's/^ *[0-9]+\*? *//' | "$__aether_find" history --stdin --reverse --query "$READLINE_LINE")" || return
  READLINE_LINE=$c
  READLINE_POINT=${#c}
}
__aether_find_dirs() {
  local d
  d="$("$__aether_find" dirs)" && [ -n "$d" ] && cd -- "$d"
}
"#;

const ZSH_FIND: &str = r#"__aether_find_files() {
  local p
  p="$("$__aether_find" files </dev/tty)"
  [[ -n $p ]] && LBUFFER+="${(q)p}"
  zle reset-prompt
}
__aether_find_history() {
  local c
  c="$(fc -rln 1 | "$__aether_find" history --stdin --query "$BUFFER")"
  [[ -n $c ]] && { BUFFER=$c; CURSOR=$#BUFFER; }
  zle reset-prompt
}
__aether_find_dirs() {
  local d
  d="$("$__aether_find" dirs </dev/tty)"
  if [[ -n $d ]]; then
    cd -- "$d"
    (( ${+functions[__aether_render]} )) && __aether_render 0
  fi
  zle reset-prompt
}
zle -N __aether_find_files
zle -N __aether_find_history
zle -N __aether_find_dirs
"#;

const ZSH_SUGGEST: &str = r#"if (( ! ${+functions[_zsh_autosuggest_start]} )); then
  for __aether_f in     /usr/share/zsh/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh     /usr/share/zsh-autosuggestions/zsh-autosuggestions.zsh     /opt/homebrew/share/zsh-autosuggestions/zsh-autosuggestions.zsh     /usr/local/share/zsh-autosuggestions/zsh-autosuggestions.zsh; do
    [[ -r $__aether_f ]] && source $__aether_f && break
  done
  unset __aether_f
fi
if (( ${+functions[_zsh_autosuggest_start]} )); then
  ZSH_AUTOSUGGEST_HIGHLIGHT_STYLE='fg={COLOR}'
else
  # zsh-autosuggestions absent : suggestion intégrée, la commande la plus
  # récente de l'historique qui commence pareil. → ou Fin l'accepte.
  typeset -g __aether_rh=''
  __aether_suggest() {
    [[ -n $__aether_rh ]] && region_highlight=("${(@)region_highlight:#${(b)__aether_rh}}")
    __aether_rh=''
    POSTDISPLAY=''
    (( CURSOR == $#BUFFER )) && [[ -n $BUFFER && $KEYMAP != vicmd ]] || return 0
    local h=${history[(r)${(b)BUFFER}?*]}
    [[ -n $h && $h != *$'\n'* ]] || return 0
    POSTDISPLAY=${h#$BUFFER}
    __aether_rh="$#BUFFER $(( $#BUFFER + $#POSTDISPLAY )) fg={COLOR}"
    region_highlight+=("$__aether_rh")
  }
  __aether_accept() {
    if [[ -n $POSTDISPLAY ]] && (( CURSOR == $#BUFFER )); then
      BUFFER+=$POSTDISPLAY
      CURSOR=$#BUFFER
      POSTDISPLAY=''
    else
      zle .$WIDGET
    fi
  }
  # Mot suivant de la suggestion (Alt+F, Ctrl+→).
  __aether_accept_word() {
    if [[ -n $POSTDISPLAY ]] && (( CURSOR == $#BUFFER )); then
      local w=${(M)POSTDISPLAY##[[:space:]]#[^[:space:]]#}
      BUFFER+=$w
      CURSOR=$#BUFFER
    else
      zle .$WIDGET
    fi
  }
  zle -N forward-char __aether_accept
  zle -N end-of-line __aether_accept
  zle -N forward-word __aether_accept_word
  zle -N emacs-forward-word __aether_accept_word
  autoload -Uz add-zle-hook-widget && add-zle-hook-widget line-pre-redraw __aether_suggest
fi
"#;

const FISH_FIND: &str = r#"function __aether_find_files
    set -l p ($__aether_find files)
    and commandline -i -- (string escape -- $p)
    commandline -f repaint
end
function __aether_find_history
    set -l c (history | $__aether_find history --stdin --query (commandline))
    and commandline -r -- $c
    commandline -f repaint
end
function __aether_find_dirs
    set -l d ($__aether_find dirs)
    and cd -- $d
    commandline -f repaint
end
"#;

fn esc_seq(hex: &str) -> String {
    rgb(hex).map(|(r, g, b)| format!("38;2;{r};{g};{b}")).unwrap_or_else(|| "0".into())
}

/// Empreinte des couleurs de saisie : le shell ne les réapplique que si elle change.
pub fn stamp(theme: &Theme) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    theme.id.hash(&mut h);
    format!("{:?}", theme.syntax).hash(&mut h);
    format!("#aether-stamp:{:016x}", h.finish())
}

/// Commandes qui appliquent les couleurs de saisie du thème.
pub fn colors(theme: &Theme, shell: Shell) -> String {
    let s = &theme.syntax;
    let get = |o: &Option<String>| o.clone().unwrap_or_else(|| theme.terminal.foreground.clone());
    let command = get(&s.command);
    let argument = theme.argument_color().to_string();
    let flag = get(&s.flag);
    let string = get(&s.string);
    let unknown = get(&s.unknown);
    let variable = get(&s.variable);
    let comment = get(&s.comment);
    let operator = get(&s.operator);
    let number = get(&s.number);
    match shell {
        Shell::Pwsh => {
            let entries = [
                ("Command", &command),
                ("Keyword", &command),
                ("Parameter", &flag),
                ("String", &string),
                ("Variable", &variable),
                ("Comment", &comment),
                ("Default", &argument),
                ("Member", &argument),
                ("Type", &variable),
                ("Operator", &operator),
                ("Number", &number),
                ("Error", &unknown),
            ];
            let mut out = String::from("if (Get-Module -Name PSReadLine) {\n  $e = [char]27\n  Set-PSReadLineOption -Colors @{\n");
            for (k, v) in entries {
                out.push_str(&format!("    {k} = \"$e[{}m\"\n", esc_seq(v)));
            }
            out.push_str("  }\n}\n");
            out
        }
        Shell::Zsh => {
            let mut out = String::from("typeset -gA ZSH_HIGHLIGHT_STYLES\n");
            let rows: [(&str, String); 21] = [
                ("command", format!("fg={command}")),
                ("builtin", format!("fg={command}")),
                ("alias", format!("fg={command}")),
                ("function", format!("fg={command}")),
                ("precommand", format!("fg={command}")),
                ("hashed-command", format!("fg={command}")),
                ("arg0", format!("fg={command}")),
                ("reserved-word", format!("fg={command}")),
                ("default", format!("fg={argument}")),
                ("path", format!("fg={argument}")),
                ("globbing", format!("fg={argument}")),
                ("single-hyphen-option", format!("fg={flag}")),
                ("double-hyphen-option", format!("fg={flag}")),
                ("single-quoted-argument", format!("fg={string}")),
                ("double-quoted-argument", format!("fg={string}")),
                ("dollar-quoted-argument", format!("fg={string}")),
                ("dollar-double-quoted-argument", format!("fg={variable}")),
                ("unknown-token", format!("fg={unknown},underline")),
                ("comment", format!("fg={comment}")),
                ("commandseparator", format!("fg={operator}")),
                ("redirection", format!("fg={operator}")),
            ];
            for (k, v) in rows {
                out.push_str(&format!("ZSH_HIGHLIGHT_STYLES[{k}]='{v}'\n"));
            }
            out
        }
        Shell::Fish => {
            let h = |c: &str| c.trim_start_matches('#').to_string();
            [
                ("fish_color_command", h(&command)),
                ("fish_color_keyword", h(&command)),
                ("fish_color_param", h(&argument)),
                ("fish_color_option", h(&flag)),
                ("fish_color_quote", h(&string)),
                ("fish_color_error", format!("{} --underline", h(&unknown))),
                ("fish_color_comment", h(&comment)),
                ("fish_color_operator", h(&operator)),
                ("fish_color_redirection", h(&operator)),
                ("fish_color_end", h(&operator)),
                ("fish_color_escape", h(&variable)),
            ]
            .iter()
            .map(|(k, v)| format!("set -g {k} {v}\n"))
            .collect()
        }
        Shell::Bash | Shell::Plain => "# Bash ne permet pas de colorer la ligne en cours de saisie.\n".into(),
    }
}

/// `C:\Program Files\x` → `/c/Program Files/x` (Git Bash, MSYS).
pub fn to_msys_path(p: &str) -> String {
    let bytes = p.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_lowercase();
        format!("/{drive}{}", p[2..].replace('\\', "/"))
    } else {
        p.replace('\\', "/")
    }
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn init(shell: Shell, opts: &InitOptions) -> String {
    let mut script = base_init(shell, opts);
    let extra = plugins(shell, &opts.plugins);
    if !extra.is_empty() {
        script.push_str("\n# Plugins d'Aether (plugins.toml)\n");
        script.push_str(&extra);
    }
    script
}

fn base_init(shell: Shell, opts: &InitOptions) -> String {
    match shell {
        Shell::Pwsh => PWSH
            .replace("{BIN}", &ps_quote(&opts.bin))
            .replace("{FETCH}", &opts.fetch.as_deref().map(|f| format!("& {}\n", ps_quote(f))).unwrap_or_default()),
        Shell::Zsh => ZSH
            .replace("{BIN}", &sh_quote(&opts.bin))
            .replace("{FETCH}", &opts.fetch.as_deref().map(|f| format!("{}\n", sh_quote(f))).unwrap_or_default()),
        Shell::Bash => {
            let bin = if cfg!(windows) { to_msys_path(&opts.bin) } else { opts.bin.clone() };
            let fetch = opts.fetch.as_deref().map(|f| if cfg!(windows) { to_msys_path(f) } else { f.to_string() });
            BASH.replace("{BIN}", &sh_quote(&bin)).replace("{FETCH}", &fetch.map(|f| format!("{}\n", sh_quote(&f))).unwrap_or_default())
        }
        Shell::Fish => FISH
            .replace("{BIN}", &sh_quote(&opts.bin))
            .replace("{FETCH}", &opts.fetch.as_deref().map(|f| format!("{}\n", sh_quote(f))).unwrap_or_default()),
        Shell::Plain => String::new(),
    }
}

const PWSH: &str = r#"# AETHER — intégration PowerShell (générée par « aether-prompt init pwsh »)
$global:__AetherBin = {BIN}
$global:__AetherStamp = ''
$global:__AetherCode = 0
$global:__AetherLastId = -1
$global:__AetherTransient = $false
$global:__AetherLastDir = $null

function global:__AetherRun([string[]]$ArgList) {
  $previous = [Console]::OutputEncoding
  try {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
    return @(& $global:__AetherBin @ArgList)
  } finally {
    [Console]::OutputEncoding = $previous
  }
}

function global:__AetherColors {
  $script = (__AetherRun @('colors', 'pwsh')) -join "`n"
  if ($script) { Invoke-Expression $script }
}

function global:prompt {
  $succeeded = $?
  $nativeCode = $global:LASTEXITCODE
  $duration = 0
  $record = $false
  $last = Get-History -Count 1
  if ($last -and $last.Id -ne $global:__AetherLastId) {
    # La toute première invite ne compte pas : l'historique vient d'une session précédente.
    $record = $global:__AetherLastId -ne -1
    $global:__AetherLastId = $last.Id
    $global:__AetherCode = if ($succeeded) { 0 } elseif ($nativeCode) { $nativeCode } else { 1 }
    $duration = [int]($last.EndExecutionTime - $last.StartExecutionTime).TotalMilliseconds
    if ($record) { $env:AETHER_CMD = $last.CommandLine }
  }
  $esc = [char]27
  $bel = [char]7
  $osc = "$esc]133;D;$($global:__AetherCode)$bel"
  $location = $ExecutionContext.SessionState.Path.CurrentLocation
  $cwd = ''
  if ($location.Provider.Name -eq 'FileSystem') {
    $cwd = $location.ProviderPath
    $osc += "$esc]9;9;`"$cwd`"$bel"
  }
  $width = 0
  try { $width = $Host.UI.RawUI.WindowSize.Width } catch {}
  $arguments = @('prompt', '--shell', 'pwsh', '--status', "$($global:__AetherCode)", '--duration', "$duration", '--width', "$width", '--time', (Get-Date -Format 'HH:mm'), '--stamp')
  if ($cwd) { $arguments += @('--cwd', $cwd) }
  if ($record) { $arguments += '--record' }
  if (-not $global:__AetherTransient -and $cwd -ne $global:__AetherLastDir) {
    $global:__AetherLastDir = $cwd
    $arguments += '--entered'
  }
  if ($global:__AetherTransient) {
    $global:__AetherTransient = $false
    $arguments += '--transient'
  }
  $out = __AetherRun $arguments
  if ($record) { Remove-Item Env:AETHER_CMD -ErrorAction SilentlyContinue }
  if ($out.Count -gt 0 -and "$($out[0])".StartsWith('#aether-stamp:')) {
    if ($out[0] -ne $global:__AetherStamp) {
      $global:__AetherStamp = $out[0]
      __AetherColors
    }
    $out = @($out | Select-Object -Skip 1)
  }
  $global:LASTEXITCODE = $nativeCode
  $osc + ($out -join "`n")
}

# Prompt transitoire : à la validation, la ligne de commande se réduit au symbole.
if (Get-Module -Name PSReadLine) {
  Set-PSReadLineKeyHandler -Key Enter -BriefDescription AetherAcceptLine -ScriptBlock {
    $global:__AetherTransient = $true
    [Microsoft.PowerShell.PSConsoleReadLine]::InvokePrompt()
    [Microsoft.PowerShell.PSConsoleReadLine]::AcceptLine()
  }
}
{FETCH}"#;

const ZSH: &str = r#"# AETHER — intégration Zsh (générée par « aether-prompt init zsh »)
zmodload zsh/datetime 2>/dev/null
typeset -g __aether_bin={BIN}
typeset -g __aether_stamp='' __aether_code=0 __aether_start='' __aether_cmd='' __aether_lastdir=''

__aether_preexec() { __aether_start=$EPOCHREALTIME; __aether_cmd=$1 }

__aether_render() {
  local out first
  out="$(AETHER_CMD="$__aether_cmd" "$__aether_bin" prompt --shell zsh --status "$__aether_code" --duration "${1:-0}" --width "$COLUMNS" --time "$(strftime %H:%M $EPOCHSECONDS)" --cwd "$PWD" --stamp "${@:2}")"
  first=${out%%$'\n'*}
  if [[ $first == '#aether-stamp:'* ]]; then
    [[ $out == *$'\n'* ]] && out=${out#*$'\n'} || out=''
    if [[ $first != $__aether_stamp ]]; then
      __aether_stamp=$first
      eval "$("$__aether_bin" colors zsh)"
    fi
  fi
  PROMPT=$out
}

__aether_precmd() {
  __aether_code=$?
  local dur=0
  local -a flags
  if [[ -n $__aether_start ]]; then
    dur=$(( (EPOCHREALTIME - __aether_start) * 1000 ))
    dur=${dur%.*}
    __aether_start=''
    flags+=(--record)
  fi
  if [[ $PWD != "$__aether_lastdir" ]]; then
    __aether_lastdir=$PWD
    flags+=(--entered)
  fi
  printf '\e]133;D;%s\a\e]7;file://%s%s\a' "$__aether_code" "$HOST" "$PWD"
  __aether_render "$dur" "${flags[@]}"
  __aether_cmd=''
}

__aether_line_finish() {
  POSTDISPLAY=''
  __aether_render 0 --transient
  zle reset-prompt
}

autoload -Uz add-zsh-hook
add-zsh-hook precmd __aether_precmd
add-zsh-hook preexec __aether_preexec
zle -N zle-line-finish __aether_line_finish

# Coloration de la ligne tapée : zsh-syntax-highlighting, s'il est installé.
if (( ! ${+functions[_zsh_highlight]} )); then
  for __aether_f in \
    /usr/share/zsh/plugins/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh \
    /usr/share/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh \
    /opt/homebrew/share/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh \
    /usr/local/share/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh; do
    [[ -r $__aether_f ]] && source $__aether_f && break
  done
  unset __aether_f
fi
{FETCH}"#;

const BASH: &str = r#"# AETHER — intégration Bash (générée par « aether-prompt init bash »)
__aether_bin={BIN}
__aether_histnum=''
__aether_lastdir=''

__aether_prompt() {
  local code=$?
  printf '\e]133;D;%s\a\e]7;file://%s%s\a' "$code" "${HOSTNAME:-localhost}" "$PWD"
  # Dernière ligne de l'historique : « 123  commande ». Un nouveau numéro = une commande lancée.
  local h num cmd='' flags=()
  h=$(HISTTIMEFORMAT= builtin history 1 2>/dev/null)
  h=${h#"${h%%[![:space:]]*}"}
  num=${h%%[!0-9]*}
  if [[ -n $num && $num != "$__aether_histnum" ]]; then
    if [[ -n $__aether_histnum ]]; then
      cmd=${h#"$num"}
      cmd=${cmd#\*}
      cmd=${cmd#"${cmd%%[![:space:]]*}"}
      flags+=(--record)
    fi
    __aether_histnum=$num
  fi
  if [[ $PWD != "$__aether_lastdir" ]]; then
    __aether_lastdir=$PWD
    flags+=(--entered)
  fi
  local out
  out="$(AETHER_CMD="$cmd" "$__aether_bin" prompt --shell bash --status "$code" --width "${COLUMNS:-0}" --time "$(printf '%(%H:%M)T' -1)" --cwd "$PWD" ${flags[@]+"${flags[@]}"})"
  PS1="$out${__aether_mark-}"
  return $code
}

PROMPT_COMMAND="__aether_prompt${PROMPT_COMMAND:+;$PROMPT_COMMAND}"
{FETCH}"#;

const FISH: &str = r#"# AETHER — intégration Fish (générée par « aether-prompt init fish »)
set -g __aether_bin {BIN}
set -g __aether_stamp ''
set -g __aether_lastdir ''

function __aether_postexec --on-event fish_postexec
    set -g __aether_cmd $argv[1]
end

function fish_prompt
    set -l code $status
    printf '\e]133;D;%s\a\e]7;file://%s%s\a' $code (hostname) $PWD
    set -l flags
    set -l cmd ''
    if set -q __aether_cmd
        set flags --record
        set cmd $__aether_cmd
        set -e __aether_cmd
    end
    if test "$PWD" != "$__aether_lastdir"
        set -g __aether_lastdir $PWD
        set -a flags --entered
    end
    set -l out (env AETHER_CMD="$cmd" $__aether_bin prompt --shell fish --status $code --duration $CMD_DURATION --width $COLUMNS --time (date +%H:%M) --cwd $PWD --stamp $flags)
    if string match -q '#aether-stamp:*' -- $out[1]
        if test "$out[1]" != "$__aether_stamp"
            set -g __aether_stamp $out[1]
            $__aether_bin colors fish | source
        end
        set -e out[1]
    end
    string join \n -- $out
end
{FETCH}"#;

#[cfg(test)]
mod tests {
    use super::*;
    use aether_config::defaults::BUILTIN_THEMES;

    fn theme(id: &str) -> Theme {
        let text = BUILTIN_THEMES.iter().find(|(p, _)| p.ends_with(&format!("/{id}.toml"))).unwrap().1;
        let mut t: Theme = toml::from_str(text).unwrap();
        t.fill_defaults();
        t
    }

    #[test]
    fn pwsh_colors_follow_theme_and_argument_rule() {
        let t = theme("minimal"); // argument = "command"
        let out = colors(&t, Shell::Pwsh);
        let cmd = esc_seq(t.syntax.command.as_deref().unwrap());
        assert!(out.contains(&format!("Command = \"$e[{cmd}m\"")), "{out}");
        assert!(out.contains(&format!("Default = \"$e[{cmd}m\"")), "{out}");
    }

    #[test]
    fn zsh_and_fish_colors() {
        let t = theme("aether");
        let z = colors(&t, Shell::Zsh);
        assert!(z.contains("ZSH_HIGHLIGHT_STYLES[unknown-token]='fg=#f38ba8,underline'"), "{z}");
        assert!(z.contains("ZSH_HIGHLIGHT_STYLES[default]='fg=#f9e2af'"));
        let f = colors(&t, Shell::Fish);
        assert!(f.contains("set -g fish_color_command a6e3a1"), "{f}");
        assert!(f.contains("set -g fish_color_error f38ba8 --underline"));
    }

    #[test]
    fn init_scripts_embed_paths_safely() {
        let opts = InitOptions { bin: "C:\\Program Files\\Aether\\aether-prompt.exe".into(), fetch: None, ..Default::default() };
        let p = init(Shell::Pwsh, &opts);
        assert!(p.contains("$global:__AetherBin = 'C:\\Program Files\\Aether\\aether-prompt.exe'"));
        assert!(!p.contains("{FETCH}"));
        let opts = InitOptions { bin: "/opt/it's/aether-prompt".into(), fetch: Some("/opt/aefetch".into()), ..Default::default() };
        let z = init(Shell::Zsh, &opts);
        assert!(z.contains("__aether_bin='/opt/it'\\''s/aether-prompt'"), "{z}");
        assert!(z.trim_end().ends_with("'/opt/aefetch'"));
    }

    #[test]
    fn plugin_hooks_per_shell() {
        let p = PluginInit {
            jump: Some(("/opt/aejump".into(), "j".into())),
            find: Some(("/opt/aefind".into(), ["ctrl+t".into(), "ctrl+r".into(), "".into()])),
            files: Some("/opt/aefm".into()),
            suggest: Some("#6c7086".into()),
            hist: Some(("/opt/aehist".into(), "ctrl+r".into())),
        };
        let pw = plugins(Shell::Pwsh, &p);
        assert!(pw.contains("function global:j { $p = __AetherPlugin '/opt/aejump' (@('query') + $args)"), "{pw}");
        assert!(pw.contains("function global:ji "));
        assert!(pw.contains("-Chord 'Ctrl+t'") && pw.contains("-Chord 'Ctrl+r'"));
        assert!(!pw.contains("AetherFindDirs"), "raccourci vide = pas de raccourci");
        assert!(pw.contains("PredictionSource History"));
        assert!(pw.contains("function global:aefm"));
        assert!(pw.contains("Set-Alias -Name aefiles -Value aefm"));
        let b = plugins(Shell::Bash, &p);
        assert!(b.contains("bind -x '\"\\C-t\": __aether_find_files'"), "{b}");
        assert!(b.contains("j() { local p;"));
        let z = plugins(Shell::Zsh, &p);
        assert!(z.contains("bindkey '^R' __aether_find_history"), "{z}");
        assert!(z.contains("ZSH_AUTOSUGGEST_HIGHLIGHT_STYLE='fg=#6c7086'"));
        let f = plugins(Shell::Fish, &p);
        assert!(f.contains("bind \\ct __aether_find_files"), "{f}");
        assert!(f.contains("set -g fish_color_autosuggestion 6c7086"));
        assert!(pw.contains("AetherHist") && pw.contains("__AetherPlugin '/opt/aehist' @('--shell', 'pwsh'"), "{pw}");
        assert!(b.contains("bind -x '\"\\C-r\": __aether_hist'"), "{b}");
        assert!(z.contains("bindkey '^R' __aether_hist"));
        assert!(f.contains("bind \\cr __aether_hist"));
        assert!(plugins(Shell::Pwsh, &PluginInit::default()).is_empty());
    }

    #[test]
    fn msys_paths() {
        assert_eq!(to_msys_path("C:\\Users\\k\\bin\\x.exe"), "/c/Users/k/bin/x.exe");
        assert_eq!(to_msys_path("/usr/bin/x"), "/usr/bin/x");
    }

    #[test]
    fn stamp_changes_with_syntax_only() {
        let a = theme("aether");
        let mut b = a.clone();
        assert_eq!(stamp(&a), stamp(&b));
        b.syntax.command = Some("#000000".into());
        assert_ne!(stamp(&a), stamp(&b));
    }
}
