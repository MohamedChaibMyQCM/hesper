#!/usr/bin/env bash
# Build bitrate_change.exe with the same FFmpeg as the engine. MSYS2 UCRT64 shell.
# Usage: engine/tests/build.sh <ffmpeg folder with include and lib> <output>
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
lib="$1/lib"
extra=()
for archive in "$lib"/*.a; do
  extra+=("$archive")
done
gcc -O2 -Wall -Wextra -static -I"$1/include" "$here/bitrate_change.c" -o "$2" \
  -Wl,--start-group "${extra[@]}" -Wl,--end-group \
  -lole32 -luuid -lmfuuid -lstrmiids -lmfplat -lbcrypt -lsecur32 -lws2_32 -luser32 -lgdi32 -ladvapi32 -lshlwapi -lstdc++ -lz -llzma -lm
