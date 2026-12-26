#!/usr/bin/env bash
# Fetch the pinned Sunshine version and apply the Hesper patches.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
target="${1:?Usage: engine/prepare.sh <folder>}"
commit="$(tr -d '[:space:]' < "$here/SUNSHINE_COMMIT")"

git init -q "$target"
cd "$target"
git config core.autocrlf false
git config user.name "Hesper build"
git config user.email "build@localhost"
git fetch -q --depth 1 https://github.com/SunshineStream/Sunshine.git "$commit"
git checkout -q FETCH_HEAD
git submodule update --init --recursive --depth 1
git am -q "$here"/patches/*.patch
git log --oneline -3
