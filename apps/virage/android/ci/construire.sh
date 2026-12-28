#!/usr/bin/env bash
set -euo pipefail
racine="$(cd "$(dirname "$0")/../../../.." && pwd)"
: "${KEYSTORE_B64:?clé de signature absente}"
sdkmanager "platforms;android-37.0" "build-tools;36.0.0" "ndk;28.2.13676358"
export VIRAGE_KEYSTORE="$RUNNER_TEMP/virage.jks" VIRAGE_KEYSTORE_PASSWORD="$KEYSTORE_PASSWORD"
base64 -d <<<"$KEYSTORE_B64" > "$VIRAGE_KEYSTORE"

cd "$racine/apps/virage/android"
./gradlew testDebugUnitTest bundleRelease assembleRelease "-PversionCode=$GITHUB_RUN_NUMBER"

mkdir -p "$racine/sortie/release"
cp app/build/outputs/bundle/release/app-release.aab "$racine/sortie/release/Virage.aab"
cp app/build/outputs/apk/release/app-release.apk "$racine/sortie/release/Virage.apk"
