#!/usr/bin/env bash
set -euo pipefail
racine="$(cd "$(dirname "$0")/../../../.." && pwd)"
export CARGO_TARGET_DIR="$racine/target"
sudo apt-get update -q
sudo apt-get install -y -q --no-install-recommends unzip ffmpeg libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libasound2-dev pkg-config gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64
rustup target add --toolchain stable x86_64-pc-windows-gnu
mkdir -p "$racine/web/plbls/dist"

cd "$racine"
node --test "apps/estompe/crates/core/src/ia/*.test.mjs"

cd "$racine/apps/estompe/crates/core"
cargo test

cd "$racine/apps/estompe/windows/src-tauri"
cargo test --lib
cargo test --lib --features instant-replay replay
TAURI_ENV_PLATFORM=windows node ../scripts/fetch-ffmpeg.mjs
test -s binaries/ffmpeg.exe
cargo check --lib --target x86_64-pc-windows-gnu --features "instant-replay capture-fenetre"
DOCS_RS=1 cargo check --lib --target x86_64-pc-windows-gnu --features "instant-replay livekit-native"

faux="$(mktemp -d)"
cat > "$faux/cc" <<'FIN'
#!/bin/sh
while [ $# -gt 0 ]; do [ "$1" = -o ] && : > "$2"; shift; done
exit 0
FIN
cat > "$faux/ar" <<'FIN'
#!/bin/sh
for f; do case "$f" in *.a) : > "$f" ;; esac; done
FIN
chmod +x "$faux/cc" "$faux/ar"
rustup target add --toolchain stable aarch64-apple-darwin
CC_aarch64_apple_darwin="$faux/cc" CXX_aarch64_apple_darwin="$faux/cc" AR_aarch64_apple_darwin="$faux/ar" RANLIB=true DOCS_RS=1 \
  cargo check --lib --tests --target aarch64-apple-darwin --features livekit-native
