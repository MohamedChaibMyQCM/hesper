#!/usr/bin/env bash
# Build client.exe. MSYS2 UCRT64 shell. Usage: tests/stream/build.sh <moonlight-common-c folder> <output>
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cmake -S "$1" -B "$work" -G Ninja -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DOPENSSL_USE_STATIC_LIBS=ON > /dev/null
ninja -C "$work" > "$work/log" || { cat "$work/log"; exit 1; }
gcc -O2 -Wall -Wextra -static -I"$1/src" "$here/client.c" -o "$2" \
  "$work/libmoonlight-common-c.a" "$work/enet/libenet.a" -lcrypto -lws2_32 -lwinmm -lcrypt32 -lgdi32 -ladvapi32 -luser32 -lbcrypt
