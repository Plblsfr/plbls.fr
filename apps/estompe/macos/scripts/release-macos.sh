#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../windows"
export PATH="$PWD/../../../node_modules/.bin:$PATH"
if [ -n "${CI:-}" ]; then echo "Version : $(node ../../../scripts/estompe/bump-version.mjs --apply)"; fi
MAJ=false
if [ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then MAJ=true; fi
PROFILE="${PROFILE:-release}"
tauri build --target universal-apple-darwin --config "{\"bundle\":{\"createUpdaterArtifacts\":$MAJ}}" -- --profile "$PROFILE"
VERSION=$(node -p "require('./src-tauri/tauri.conf.json').version")
SRC=src-tauri/target/universal-apple-darwin/$PROFILE/bundle
OUT=../../../web/estompe/plateforme/dist-updates
codesign --verify --deep --strict "$SRC/macos/Plbls.app"
mkdir -p "$OUT"
cp "$SRC/dmg/Plbls_${VERSION}_universal.dmg" "$OUT/Estompe.dmg"
if [ "$MAJ" = true ]; then
  cp "$SRC/macos/Plbls.app.tar.gz" "$OUT/Plbls_${VERSION}.app.tar.gz"
  cp "$SRC/macos/Plbls.app.tar.gz.sig" "$OUT/Plbls_${VERSION}.app.tar.gz.sig"
fi
echo "Prêt : web/estompe/plateforme/dist-updates/Estompe.dmg"
