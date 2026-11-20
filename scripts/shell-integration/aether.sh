# Intégration shell AETHER pour Bash et Zsh (Git Bash, WSL, Linux).
# Envoie le dossier courant (OSC 7) et le code de sortie (OSC 133;D).
#
# Installation : ajoutez à ~/.bashrc ou ~/.zshrc :
#   source /chemin/vers/Aether-Terminal/scripts/shell-integration/aether.sh
# Sous WSL, le dépôt Windows est visible sous /mnt/c/… .
# Le script ne fait rien hors d'Aether.

[ "${TERM_PROGRAM:-}" = "Aether" ] || return 0
[ -n "${__AETHER_INTEGRATION:-}" ] && return 0
__AETHER_INTEGRATION=1

__aether_prompt() {
  local code=$?
  printf '\033]133;D;%s\007\033]7;file://%s%s\007' "$code" "${HOSTNAME:-localhost}" "$PWD"
  return $code
}

if [ -n "${ZSH_VERSION:-}" ]; then
  typeset -ga precmd_functions
  precmd_functions=(__aether_prompt $precmd_functions)
elif [ -n "${BASH_VERSION:-}" ]; then
  PROMPT_COMMAND="__aether_prompt${PROMPT_COMMAND:+;$PROMPT_COMMAND}"
fi
