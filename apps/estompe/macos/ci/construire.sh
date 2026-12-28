#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
updates=web/estompe/plateforme/dist-updates
rustup target add --toolchain stable aarch64-apple-darwin x86_64-apple-darwin
npm ci
apps/estompe/macos/scripts/release-macos.sh
apps/estompe/macos/scripts/essai-demarrage.sh "$updates/Estompe.dmg" "$RUNNER_TEMP/essai"
mkdir -p sortie/release
cp "$updates"/Plbls_*.app.tar.gz "$updates"/Plbls_*.app.tar.gz.sig sortie/
cp "$updates/Estompe.dmg" sortie/release/
