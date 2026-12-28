#!/usr/bin/env bash
set -euo pipefail
natifs="$(realpath "${1:?usage : $0 <dossier des apps>}")"
cd "$(dirname "$0")/../../.."
updates=web/estompe/plateforme/dist-updates
npm ci
node scripts/estompe/bump-version.mjs --apply
npm --prefix web/estompe run build
mkdir -p "$updates"
find "$natifs" -type f -exec cp -t "$updates" {} +
node apps/estompe/macos/scripts/ajouter-latest.mjs "$updates"
ls -l "$updates"
