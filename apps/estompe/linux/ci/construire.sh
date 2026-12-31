#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
: "${TAURI_SIGNING_PRIVATE_KEY:?clé de signature absente}"
node scripts/estompe/bump-version.mjs --apply
apps/estompe/linux/ci/verifier.sh
node apps/estompe/linux/scripts/publier.mjs sortie
