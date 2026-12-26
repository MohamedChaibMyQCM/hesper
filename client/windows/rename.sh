#!/usr/bin/env bash
# Put our name in the sentences people read, and in their 30 translations.
# A script, because as a patch it would be thousands of lines. Run in the app's source folder.
set -euo pipefail
sed -i -E '/(qsTr|\btr)\(/s/Moonlight/Hesper/g' app/gui/*.qml app/gui/*.cpp app/cli/*.cpp app/streaming/session.cpp
sed -i 's/Moonlight/Hesper/g' app/languages/*.ts
