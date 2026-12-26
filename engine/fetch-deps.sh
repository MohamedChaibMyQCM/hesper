#!/usr/bin/env bash
# Optional, for slow connections: fetch only the exact versions Sunshine pins,
# without their full history. Sunshine's own way downloads several gigabytes.
# Then pass the printed options to engine/build.sh.
set -euo pipefail
source_folder="$(cd "${1:?Usage: engine/fetch-deps.sh <Sunshine folder> <deps folder>}" && pwd)"
mkdir -p "$2"
deps="$(cd "$2" && pwd)"
lock="$source_folder/package-lock.cmake"
# Windows paths for CMake.
shown="$(cygpath -m "$deps" 2>/dev/null || echo "$deps")"

pin() { sed -n "s/^set($1 \(.*\))$/\1/p" "$lock"; }

fetch() { # name, repository, version, submodules...
  local folder="$deps/$1" repository="$2" version="$3"
  shift 3
  if [[ "$(cat "$folder/.hesper-version" 2>/dev/null)" != "$version" ]]; then
    git -c init.defaultBranch=main init -q "$folder"
    git -C "$folder" config core.autocrlf false
    git -C "$folder" fetch -q --depth 1 "https://github.com/$repository.git" "$version"
    git -C "$folder" checkout -q -f FETCH_HEAD
    for module in "$@"; do
      git -C "$folder" submodule update -q --init --depth 1 "$module"
    done
    echo "$version" > "$folder/.hesper-version"
  fi
}
option() { printf -- '-DCPM_%s_SOURCE=%s/%s ' "$1" "$shown" "$1"; }

fetch tray LizardByte/tray "$(pin TRAY_TAG)" third-party/lizardbyte-common
fetch build_deps LizardByte/build-deps "$(pin BUILD_DEPS_TAG)"
fetch glad Dav1dde/glad "$(pin GLAD_TAG)"
fetch libvirtualhid LizardByte/libvirtualhid "$(pin LIBVIRTUALHID_COMMIT)" third-party/lizardbyte-common
fetch nvapi NVIDIA/nvapi "$(pin NVAPI_COMMIT)"
fetch vigemclient LizardByte/Virtual-Gamepad-Emulation-Client "$(pin VIGEMCLIENT_COMMIT)"
fetch libdisplaydevice LizardByte/libdisplaydevice "$(pin LIBDISPLAYDEVICE_TAG)"
fetch moonlight-common-c moonlight-stream/moonlight-common-c "$(pin MOONLIGHT_COMMON_C_COMMIT)" enet nanors
fetch simple_web_server LizardByte-infrastructure/Simple-Web-Server "$(pin SIMPLE_WEB_SERVER_COMMIT)"
for name in tray build_deps glad libvirtualhid nvapi vigemclient libdisplaydevice moonlight-common-c simple_web_server; do option "$name"; done
echo
