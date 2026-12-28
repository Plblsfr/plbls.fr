#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
sdkmanager "platforms;android-37.0" "build-tools;36.0.0" "ndk;28.2.13676358"
./gradlew lint testDebugUnitTest assembleDebugAndroidTest
