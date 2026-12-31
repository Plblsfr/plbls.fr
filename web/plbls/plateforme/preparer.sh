#!/usr/bin/env bash
set -euo pipefail
natifs="$(realpath "${1:?usage : $0 <dossier des apps>}")"
cd "$(dirname "$0")/../../.."
updates=web/plbls/plateforme/dist-updates
npm ci
node scripts/estompe/bump-version.mjs --apply
npm --prefix web/plbls run build
mkdir -p "$updates"
find "$natifs" -type f ! -name '*.aab' -exec cp -t "$updates" {} +
node apps/estompe/macos/scripts/ajouter-latest.mjs "$updates"
ls -l "$updates"
