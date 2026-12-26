#!/usr/bin/env bash
# Fetch the pinned Moonlight for PC and its libraries, and apply the Hesper patches.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
target="${1:?Usage: client/windows/prepare.sh <folder>}"
commit="$(tr -d '[:space:]' < "$here/MOONLIGHT_COMMIT")"
libraries=https://github.com/moonlight-stream/moonlight-qt-deps/releases/download/v19/windows-x64.zip
libraries_hash=65ff1bd439222e1e2750054f960dcd6fac46190027da16db7403e345c295f10f

git init -q "$target"
cd "$target"
git config core.autocrlf false
git config user.name "Hesper build"
git config user.email "build@localhost"
git fetch -q --depth 1 https://github.com/moonlight-stream/moonlight-qt.git "$commit"
git checkout -q FETCH_HEAD
git submodule update --init --recursive --depth 1
git -C moonlight-common-c/moonlight-common-c apply "$here/../common/clipboard.patch"
bash "$here/rename.sh"
git commit -qam "Say Hesper, not Moonlight, in every language"
git am -q --keep-cr "$here"/patches/*.patch

mkdir -p libs/windows
curl -sfL -o libs/x64.zip "$libraries"
echo "$libraries_hash  libs/x64.zip" | sha256sum -c -
python -c "import zipfile; zipfile.ZipFile('libs/x64.zip').extractall('libs/windows')"
rm libs/x64.zip
git log --oneline -6
