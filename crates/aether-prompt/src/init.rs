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
pub struct InitOptions {
    /// Chemin absolu de `aether-prompt`.
    pub bin: String,
    /// Chemin de `aefetch` si le plugin est activé au démarrage.
    pub fetch: Option<String>,
}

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
  $last = Get-History -Count 1
  if ($last -and $last.Id -ne $global:__AetherLastId) {
    $global:__AetherLastId = $last.Id
    $global:__AetherCode = if ($succeeded) { 0 } elseif ($nativeCode) { $nativeCode } else { 1 }
    $duration = [int]($last.EndExecutionTime - $last.StartExecutionTime).TotalMilliseconds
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
  if ($global:__AetherTransient) {
    $global:__AetherTransient = $false
    $arguments += '--transient'
  }
  $out = __AetherRun $arguments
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
typeset -g __aether_stamp='' __aether_code=0 __aether_start=''

__aether_preexec() { __aether_start=$EPOCHREALTIME }

__aether_render() {
  local out first
  out="$("$__aether_bin" prompt --shell zsh --status "$__aether_code" --duration "${1:-0}" --width "$COLUMNS" --time "$(strftime %H:%M $EPOCHSECONDS)" --cwd "$PWD" --stamp $2)"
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
  if [[ -n $__aether_start ]]; then
    dur=$(( (EPOCHREALTIME - __aether_start) * 1000 ))
    dur=${dur%.*}
    __aether_start=''
  fi
  printf '\e]133;D;%s\a\e]7;file://%s%s\a' "$__aether_code" "$HOST" "$PWD"
  __aether_render "$dur"
}

__aether_line_finish() {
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

__aether_prompt() {
  local code=$?
  printf '\e]133;D;%s\a\e]7;file://%s%s\a' "$code" "${HOSTNAME:-localhost}" "$PWD"
  local out
  out="$("$__aether_bin" prompt --shell bash --status "$code" --width "${COLUMNS:-0}" --time "$(printf '%(%H:%M)T' -1)" --cwd "$PWD")"
  PS1="$out"
  return $code
}

PROMPT_COMMAND="__aether_prompt${PROMPT_COMMAND:+;$PROMPT_COMMAND}"
{FETCH}"#;

const FISH: &str = r#"# AETHER — intégration Fish (générée par « aether-prompt init fish »)
set -g __aether_bin {BIN}
set -g __aether_stamp ''

function fish_prompt
    set -l code $status
    printf '\e]133;D;%s\a\e]7;file://%s%s\a' $code (hostname) $PWD
    set -l out ($__aether_bin prompt --shell fish --status $code --duration $CMD_DURATION --width $COLUMNS --time (date +%H:%M) --cwd $PWD --stamp)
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
        let opts = InitOptions { bin: "C:\\Program Files\\Aether\\aether-prompt.exe".into(), fetch: None };
        let p = init(Shell::Pwsh, &opts);
        assert!(p.contains("$global:__AetherBin = 'C:\\Program Files\\Aether\\aether-prompt.exe'"));
        assert!(!p.contains("{FETCH}"));
        let opts = InitOptions { bin: "/opt/it's/aether-prompt".into(), fetch: Some("/opt/aefetch".into()) };
        let z = init(Shell::Zsh, &opts);
        assert!(z.contains("__aether_bin='/opt/it'\\''s/aether-prompt'"), "{z}");
        assert!(z.trim_end().ends_with("'/opt/aefetch'"));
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
