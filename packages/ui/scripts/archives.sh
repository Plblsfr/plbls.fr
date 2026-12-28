#!/usr/bin/env bash
set -euo pipefail
sortie="$(realpath "${1:?usage : $0 <dossier>}")"
cd "$(dirname "$0")/.."
npm ci --prefix ../..
npm run build
nom="plbls-ui-v$(jq -r .version package.json)"
tar -czf "$sortie/$nom.tgz" --transform "s,^dist,$nom," dist
(cd dist && zip -qr "$sortie/$nom.zip" .)
