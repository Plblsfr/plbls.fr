#!/usr/bin/env bash
set -euo pipefail
racine="$(cd "$(dirname "$0")/../../../.." && pwd)"
journal="$racine/sortie"
mkdir -p "$journal"
sdkmanager "platforms;android-37.0" "build-tools;36.0.0" "ndk;28.2.13676358" platform-tools emulator "system-images;android-37.0;google_apis;x86_64"

sudo chmod 666 /dev/kvm
echo no | avdmanager create avd --name virage --package "system-images;android-37.0;google_apis;x86_64" --device pixel_6
nohup "$ANDROID_HOME/emulator/emulator" -avd virage -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect -memory 4096 > "$journal/emulateur.log" 2>&1 &
limite=$((SECONDS + 600))
until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r")" = 1 ]; do
  [ "$SECONDS" -lt "$limite" ] || { cat "$journal/emulateur.log"; exit 1; }
  sleep 5
done
adb emu geo fix -4.479738 48.407814

cd "$racine/apps/virage/android"
trap 'adb logcat -d > "$journal/logcat.txt" || true; cp -r app/build/reports/androidTests "$journal/" || true; adb emu kill || true' EXIT
./gradlew connectedDebugAndroidTest
