#!/usr/bin/env bash
set -euo pipefail
racine="$(cd "$(dirname "$0")/../../../.." && pwd)"
cd "$racine"
updates=web/estompe/plateforme/dist-updates
mkdir -p "$HOME/.cargo/registry" "$HOME/.cargo/git" sortie/release

docker run --rm -v "$racine:$racine" -w "$racine" \
  -v "$HOME/.cargo/registry:/opt/cargo/registry" -v "$HOME/.cargo/git:/opt/cargo/git" \
  -e CI -e NATIVE_ALPHA -e TAURI_SIGNING_PRIVATE_KEY ghcr.io/plblsfr/estompe-ci:4 \
  bash -euo pipefail -c 'npm ci && apps/estompe/windows/scripts/release-windows.sh "$1"' _ "Version $(git rev-parse --short=7 HEAD)"

cp "$updates"/Estompe_*_x64-setup.exe* "$updates/latest.json" "$updates/web.json" sortie/
cp "$updates/Estompe-setup.exe" sortie/release/
