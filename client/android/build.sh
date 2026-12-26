#!/usr/bin/env bash
# Test and build the Hesper app. "release" makes an unsigned release instead of the test version.
set -euo pipefail
cd "${1:?Usage: client/android/build.sh <folder> [release]}"
kind=Debug; [ "${2:-}" = release ] && kind=Release

if [ ! -f local.properties ]; then
    sdk="${ANDROID_HOME:-${LOCALAPPDATA:-}/Android/Sdk}"
    [ -d "$sdk" ] || { echo "Set ANDROID_HOME to your Android SDK folder"; exit 1; }
    command -v cygpath > /dev/null && sdk="$(cygpath -m "$sdk")"
    echo "sdk.dir=${sdk//:/\\:}" > local.properties
fi
gradle=./gradlew
if command -v cygpath > /dev/null; then
    gradle=./gradlew.bat
    studio="/c/Program Files/Android/Android Studio/jbr"
    # A Java that only runs programs is not enough: this needs the compiler
    if [ -z "${JAVA_HOME:-}" ] || [ ! -e "$(cygpath "$JAVA_HOME")/bin/javac.exe" ]; then
        [ -d "$studio" ] && export JAVA_HOME="$(cygpath -w "$studio")"
    fi
fi
"$gradle" --console=plain testNonRootDebugUnitTest "assembleNonRoot$kind"
find app/build/outputs/apk -name '*.apk'
