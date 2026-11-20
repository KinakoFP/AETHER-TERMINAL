# Intégration shell AETHER pour Fish.
# Installation : copiez ce fichier dans ~/.config/fish/conf.d/
test "$TERM_PROGRAM" = "Aether"; or exit 0

function __aether_prompt --on-event fish_prompt
    set -l code $status
    printf '\e]133;D;%s\a\e]7;file://%s%s\a' $code (hostname) $PWD
end
