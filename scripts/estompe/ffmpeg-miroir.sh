#!/usr/bin/env bash
set -euo pipefail

racine="$(cd "$(dirname "$0")/../.." && pwd)"
conf="$racine/apps/estompe/windows/scripts/ffmpeg.json"
tag="$(jq -r .tag "$conf")"
archive="$(jq -r .archive "$conf")"
sha256="$(jq -r .sha256 "$conf")"
release="ffmpeg-$tag"

if gh release view "$release" --json assets --jq '.assets[].name' 2>/dev/null | grep -qxF "$archive"; then
  echo "miroir déjà publié : $release/$archive"
  exit 0
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL --retry 3 -o "$tmp/$archive" "https://github.com/BtbN/FFmpeg-Builds/releases/download/$tag/$archive"
echo "$sha256  $tmp/$archive" | sha256sum -c -

if gh release view "$release" >/dev/null 2>&1; then
  gh release upload "$release" "$tmp/$archive"
else
  gh release create "$release" "$tmp/$archive" --target "${GITHUB_SHA:-main}" --prerelease --latest=false \
    --title "ffmpeg $tag (miroir)" \
    --notes "Copie de l'archive $archive de l'autobuild $tag de BtbN/FFmpeg-Builds (LGPL version 3 ou ultérieure, sans libx264), SHA-256 $sha256. Téléchargée par apps/estompe/windows/scripts/fetch-ffmpeg.mjs pour l'app Windows et l'app native d'Estompe : BtbN supprime ses autobuilds au bout d'une quinzaine de jours."
fi
echo "miroir publié : $release/$archive"
