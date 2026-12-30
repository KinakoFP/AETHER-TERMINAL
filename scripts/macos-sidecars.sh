#!/usr/bin/env bash
# Prépare les commandes d'Aether (aefetch, aethemes…) pour les embarquer dans
# l'application macOS, à côté de l'exécutable (voir session_env::tools_dir).
# Usage : scripts/macos-sidecars.sh <triplet>, puis
#         npx tauri build --config src-tauri/sidecars.json
set -euo pipefail
target="$1"
cd "$(dirname "$0")/.."
cargo build --release --target "$target" -p aether-cli --bins
out=app/src-tauri/binaries
rm -rf "$out"
mkdir -p "$out"
list=""
for src in crates/aether-cli/src/bin/*.rs; do
  name="$(basename "$src" .rs)"
  cp "target/$target/release/$name" "$out/$name-$target"
  list="$list${list:+,}\"binaries/$name\""
done
printf '{"bundle":{"externalBin":[%s]}}\n' "$list" > app/src-tauri/sidecars.json
