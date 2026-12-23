#!/bin/sh
# Builds the Android app: the browser version, then the app around it.
#   android/build.sh            a test app (installs beside the real one)
#   android/build.sh release    the real one; signed when
#                               android/keystore.properties is there
# Needs the Android SDK (ANDROID_HOME), Java 17 or newer, and trunk.
# On an arm64 computer, AAPT2 can name an aapt2 that runs there.
set -e
cd "$(dirname "$0")/.."
kind=${1:-debug}
trunk build --release --public-url ./ web/index.html --dist android/app/build/web/www
cd android
./gradlew --console=plain ${AAPT2:+-Pandroid.aapt2FromMavenOverride="$AAPT2"} "assemble$(echo "$kind" | cut -c1 | tr a-z A-Z)$(echo "$kind" | cut -c2-)"
ls -l app/build/outputs/apk/"$kind"/*.apk
