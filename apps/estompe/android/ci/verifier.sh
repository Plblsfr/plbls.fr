#!/usr/bin/env bash
set -euo pipefail
racine="$(cd "$(dirname "$0")/../../../.." && pwd)"
export CARGO_TARGET_DIR="$racine/target"
sudo apt-get update -q
sudo apt-get install -y -q --no-install-recommends libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libasound2-dev pkg-config
mkdir -p "$racine/web/estompe/dist"
cd "$racine/apps/estompe/android/src-tauri"
cargo check
