#!/usr/bin/env bash
# Start de OpenRAW viewer (NixOS). Gebruik:
#   ./start-viewer.sh                    leeg venster, kies zelf een bestand
#   ./start-viewer.sh "pad/naar/bestek.rsx"
cd "$(dirname "$0")"
# Alleen de pakketbron gebruiken die bestaat (voorkomt een onschuldige waarschuwing).
export NIX_PATH=nixpkgs=flake:nixpkgs
if [ ! -x target/release/openraw-viewer ]; then
  echo "Viewer wordt eerst gebouwd (eenmalig enkele minuten)..."
  nix-shell --run "cargo build --release -p raw-app" || exit 1
fi
exec nix-shell --run "./target/release/openraw-viewer $(printf '%q ' "$@")"
