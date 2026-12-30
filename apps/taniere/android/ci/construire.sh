#!/usr/bin/env bash
set -euo pipefail
racine="$(cd "$(dirname "$0")/../../../.." && pwd)"
: "${KEYSTORE_B64:?clé de signature absente}"
sdkmanager "platforms;android-37.0" "build-tools;36.0.0"
export TANIERE_KEYSTORE="$RUNNER_TEMP/taniere.jks" TANIERE_KEYSTORE_PASSWORD="$KEYSTORE_PASSWORD"
base64 -d <<<"$KEYSTORE_B64" > "$TANIERE_KEYSTORE"

cd "$racine/apps/taniere/android"
./gradlew testDebugUnitTest bundleRelease assembleRelease "-PversionCode=$GITHUB_RUN_NUMBER"

mkdir -p "$racine/sortie/release"
cp app/build/outputs/bundle/release/app-release.aab "$racine/sortie/release/Taniere.aab"
cp app/build/outputs/apk/release/app-release.apk "$racine/sortie/release/Taniere.apk"
