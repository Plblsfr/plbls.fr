#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
updates=web/plbls/plateforme/dist-updates
services=apps/estompe/android/src-tauri/gen/android/app/google-services.json
: "${KEYSTORE_B64:?clé de signature absente}"

sdkmanager "platforms;android-37.0" "build-tools;36.0.0" "ndk;28.2.13676358"
export NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
rustup target add --toolchain stable aarch64-linux-android
npm ci

export ANDROID_KEYSTORE="$RUNNER_TEMP/estompe.jks" ANDROID_KEYSTORE_PASSWORD="$KEYSTORE_PASSWORD"
base64 -d <<<"$KEYSTORE_B64" > "$ANDROID_KEYSTORE"
base64 -d <<<"${GOOGLE_SERVICES_JSON_B64:-}" > "$services" 2>/dev/null || true
grep -q project_info "$services" || rm -f "$services"
apps/estompe/android/scripts/release-android.sh

mkdir -p sortie/release
cp "$updates/android.json" sortie/
cp "$updates/Estompe.apk" "$updates/Estompe.aab" sortie/release/
