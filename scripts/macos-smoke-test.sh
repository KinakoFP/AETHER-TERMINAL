#!/usr/bin/env bash
# Ouvre l'application et vérifie qu'elle démarre un shell.
# Usage : scripts/macos-smoke-test.sh "/chemin/Aether Terminal.app"
set -euo pipefail
app="$1"
"$app/Contents/MacOS/aefetch"
open "$app"
for _ in $(seq 30); do
  sleep 2
  pid="$(pgrep -x aether-terminal || true)"
  if [ -n "$pid" ] && pgrep -P "$pid" -l; then
    cat "$HOME/Library/Application Support/Aether/logs/"*
    exit 0
  fi
done
echo "Aucun shell démarré" >&2
cat "$HOME/Library/Application Support/Aether/logs/"* || true
exit 1
