#!/usr/bin/env bash
# Build the patched engine. Run in an MSYS2 UCRT64 shell, after engine/prepare.sh.
# Needs Node.js, uv and Python 3.14 from Windows on the PATH.
# JOBS=10 limits how many files compile at once.
set -euo pipefail
source_folder="$(cd "${1:?Usage: engine/build.sh <Sunshine folder> [CMake options]}" && pwd)"
shift
repo="${GITHUB_REPOSITORY:-MohamedChaibMyQCM/hesper}"
cd "$source_folder"

uv sync --locked --no-python-downloads --no-install-project

# A second configure can't find WiX when the first one already installed it here.
rm -rf build/.wix

# Our build never offers to replace itself with plain Sunshine.
BUILD_VERSION="${BUILD_VERSION:-0.1.0}" BRANCH=hesper COMMIT="$(git rev-parse HEAD)" cmake -B build -G Ninja -S . \
  -DBUILD_DOCS=OFF \
  -DBUILD_WERROR=ON "$@" \
  -DCMAKE_BUILD_TYPE=RelWithDebInfo \
  -DSUNSHINE_ASSETS_DIR=assets \
  -DSUNSHINE_DEFAULT_UPDATE_SOURCE=custom \
  "-DSUNSHINE_DEFAULT_UPDATE_CHECK_COMMAND=cmd /c exit 1" \
  -DSUNSHINE_PUBLISHER_NAME="EOSIA Hesper (modified Sunshine)" \
  -DSUNSHINE_PUBLISHER_WEBSITE="https://github.com/$repo" \
  -DSUNSHINE_PUBLISHER_ISSUE_URL="https://github.com/$repo/issues"
cmake --build build ${JOBS:+--parallel "$JOBS"}
