#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
essais=("$@")
mkdir -p web/estompe/dist

(cd apps/estompe/crates/core && cargo test "${essais[@]}")
(cd apps/estompe/android/src-tauri && cargo check)

cd apps/estompe/windows/src-tauri
cargo test --lib "${essais[@]}"
cargo test --lib --features overlay-natif "${essais[@]}" overlay_natif
cargo test --lib --features instant-replay "${essais[@]}" replay
TAURI_ENV_PLATFORM=windows node ../scripts/fetch-ffmpeg.mjs
test -s binaries/ffmpeg.exe
cargo check --lib --target x86_64-pc-windows-gnu --features "instant-replay capture-fenetre"
