#!/usr/bin/env bash
# Fetch the pinned Moonlight for Android and apply the Hesper patches.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
target="${1:?Usage: client/android/prepare.sh <folder>}"
commit="$(tr -d '[:space:]' < "$here/MOONLIGHT_COMMIT")"

git init -q "$target"
cd "$target"
git config core.autocrlf false
git config user.name "Hesper build"
git config user.email "build@localhost"
git fetch -q --depth 1 https://github.com/moonlight-stream/moonlight-android.git "$commit"
git checkout -q FETCH_HEAD
git submodule update --init --recursive --depth 1
git -C app/src/main/jni/moonlight-core/moonlight-common-c apply "$here/../common/clipboard.patch"
git am -q "$here"/patches/*.patch
# The licence texts travel inside the app.
mkdir -p app/src/main/assets
cp "$here/../../licences/android.txt" app/src/main/assets/THIRD-PARTY.txt
git log --oneline -5
