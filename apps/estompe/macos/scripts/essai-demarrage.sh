#!/usr/bin/env bash
set -euo pipefail
DMG=${1:?dmg}
SORTIE=${2:?dossier}
mkdir -p "$SORTIE"
VOLUME=$(mktemp -d)
hdiutil attach "$DMG" -nobrowse -mountpoint "$VOLUME"
cp -R "$VOLUME/Plbls.app" /Applications/
hdiutil detach "$VOLUME"
codesign -dv --verbose=2 /Applications/Plbls.app
lipo -archs /Applications/Plbls.app/Contents/MacOS/*
open /Applications/Plbls.app
sleep 25
screencapture -x "$SORTIE/demarrage.png" || echo "capture impossible"
pgrep -f /Applications/Plbls.app/Contents/MacOS/ || { echo "l'app s'est arrêtée au démarrage"; exit 1; }
