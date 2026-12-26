# Testing

```powershell
cargo test --workspace
```

| What | Where |
| --- | --- |
| Bitrate on simulated networks: a relay that drops the excess, a router that queues it, random loss, a halved connection, 2.5 Mbps | `crates/hesper-quality/tests/networks.rs` |
| Host decisions, several streams, limits, history | `apps/host/src/brain.rs` |
| Page protection: key, address, bad settings | `apps/host/src/web.rs` |
| Pairing answers, device names | `apps/host/src/devices.rs` |
| Copied text: cut, joined, replaced, broken | `apps/host/src/clips.rs` |
| The web server: limits, unclear requests, slow and silent connections | `apps/host/src/http.rs` |
| Shared files: names, broken transfers, devices, attacks on the page | `crates/hesper-files/src/`, `apps/host/src/files_tests.rs` |
| Sleep, wake-up times, restarts | `apps/host/src/power.rs`, `crates/hesper-device/src/power.rs` |
| Updates: installed, undone, forged, damaged, old, two at once | `crates/hesper-update/tests/updates.rs`, `apps/host/src/updates.rs` |
| The Windows clipboard and private marks | `crates/hesper-device/src/clipboard.rs`, in a hidden session with its own clipboard |
| Virtual screen: when it goes on and off, its settings, which chip draws it | `apps/host/src/screens.rs`, `crates/hesper-device/src/{screens,virtual_driver}.rs` |
| Ports that another program holds | `apps/host/src/ports.rs` |
| Approved apps | `apps/host/src/apps.rs`, `crates/hesper-device/src/programs.rs`, and the pairing test below with the real engine |
| Arabic: every sentence on both pages and from the Host has one | `python tools/arabic.py` |
| Messages, including broken ones | `crates/hesper-engine/src/lib.rs` |
| Real encoders changing bitrate | Intel: `engine/tests/`. NVIDIA: `test_hesper_nvenc.cpp` in patch 0003. [Results](test/ENCODERS.md) |
| The engine patch | `tests/unit/test_hesper_link.cpp` in the patch, run by the engine build |
| Controllers in Windows, as a game sees them | `test_real_controller.cpp` in patch 0012. Needs ViGEmBus |

## Try the Host without a stream

A stand-in engine plays a connection that falls from 40 to 6 Mbps after 20 seconds and returns after 50:

```powershell
cargo run -p hesper-host --example fake_engine
```

In a second terminal. The variable makes the Host accept an engine that is not a Windows service:

```powershell
$env:HESPER_TEST_ENGINE = 1; cargo run -p hesper-host
```

## Updates with a real package

The usual tests use small packages. With these variables they also use a package from `package.ps1`, the signing tool `rsign`, and the internet. Nothing is installed.

```powershell
$env:HESPER_PACKAGE = "$PWD\dist\Hesper-0.1.0-windows-x64.zip"; $env:RSIGN = 'rsign'; $env:HESPER_INTERNET = 1; cargo test -p hesper-update
```

## Pair devices with the real engine

Pairs with a right and a wrong number, refuses, removes, and tries strange names and a list that is too long. Needs no screen, and does not touch an installed Sunshine. Close Hesper first.

```sh
pip install cryptography
python tests/pairing/run.py <engine build folder> target/release/hesper-host.exe
```

With `--serve` it only keeps the engine and the page running, so you can pair a real app on port 41989.

## Stream this PC to itself

This uses the real engine, encoder, Moonlight protocol and Host, through a connection that drops from 40 to 5 Mbps and returns. The engine runs from a temporary folder on its own ports, so an installed Sunshine is not touched. The screen must be on, and a moving picture covers it for 90 seconds. With `--window` it stays in one corner, and you can go on working, but a still screen makes the numbers say less. It needs Python, `ffplay` and `openssl`.

```sh
bash tests/stream/build.sh <moonlight-common-c folder> client.exe    # MSYS2 UCRT64 shell
python tests/stream/run.py <engine build folder> client.exe target/release/hesper-host.exe
```

Add `--fixed` to see the same connection without our bitrate control, `--smooth` to keep every frame, `--slow 2000` for a weaker one, or `--fps 120 --kbps 40000` for a fast screen.

**Without a screen,** use our engine built for Linux, on a virtual screen, in a throwaway Ubuntu 24.04 (a separate WSL distribution). The Host stays the real Windows program, and the Linux kernel slows the connection down.

```sh
# In that Ubuntu, in a folder made by engine/prepare.sh:
bash scripts/linux_build.sh --step=deps --skip-cuda
bash scripts/linux_build.sh --step=cmake --skip-cuda
ninja -C build sunshine
apt-get install -y xvfb ffmpeg socat ethtool python3
# On Windows, in this repository:
cargo build --release && cargo build --release --examples
python tests/stream/run.py <path of build/sunshine in Ubuntu> client.exe target/release/hesper-host.exe --wsl <distribution>
```

Add `--pad` to play a controller during the stream, also through the weak period: every button, stick and trigger, and rumble on the way back. A script in that Ubuntu reads it as a game would; it needs `python3-evdev`. Add `--queue 400` for a router that keeps up to 400 ms of data waiting instead of dropping it. Add `--alone` to stream without the Hesper Host, as before anyone signs in; this one also works while Hesper runs on the PC.

Add `--two-screens` to switch to a second screen and back. The test then reads the received video to see that the picture changed. It needs `xserver-xorg-video-dummy` and `x11-xserver-utils` in that Ubuntu.

In Git Bash, first run `export MSYS_NO_PATHCONV=1`, or it changes the Ubuntu path.

**Status, 26 December 2026:** passed with the Linux engine ([results](test/RESULTS.md#real-video-through-a-weak-connection-26-december-2026-0830)). The Windows engine streamed with `--window` ([results](test/RESULTS.md#controllers-a-wrong-delay-and-arabic-apps-26-december-2026-1400)); a full-screen run is still to do. Windows refuses to capture while no screen is on.

## Real tests

[The test plan](test/TEST-PLAN.md) and [the first results](test/RESULTS.md).

## Test the Android app without a phone

1. In a throwaway Ubuntu 24.04 (for example a separate WSL distribution), install the packages listed at the top of `tests/android/pc.sh`, then run it as root.
2. Start an Android emulator and install the app.
3. Pair through the debug link: run `adb reverse tcp:42989 tcp:42989` and `adb reverse tcp:42984 tcp:42984`, add `127.0.0.1:42989` in the app, and run `pc.sh pin` with the number it shows.
4. Run `adb reverse --remove-all`, add `10.0.2.2:42989`, and stream.
5. Write `down` to `/tmp/link` in that Ubuntu to cut the connection, and `up` to restore it.

## Test the Windows app without a second computer

1. Start `tests/android/pc.sh` in the throwaway Ubuntu, as above.
2. Work in an empty folder with an empty file named `portable.dat`, so the app keeps its test settings there.
3. Pair with `HesperClient.exe pair 127.0.0.1:42989 --pin 4821`, then run `pc.sh pin 4821`.
4. Stream with `HesperClient.exe stream 127.0.0.1:42989 Desktop --720 --fps 30 --display-mode windowed`, wait more than 10 seconds, and cut the link as above.

To pair with the real engine and Hesper's page, use `tests/pairing/run.py --serve` and port 41989.

## Test copy and paste

`tests/clipboard/station.py` starts a program in a hidden part of Windows with its own clipboard, so a test never reads or changes what you copied.

**The Host with the Android app.** Start `tests/android/pc.sh` with `ENGINE` and `HESPER_LINK`, then `link_to_wsl`, then `python tests/clipboard/station.py run <full path of hesper-host.exe> --no-open`. Copy and look with `station.py set` and `station.py get`. On the phone, build `PhoneClipboard.java` against `android.jar`, turn it into `clip.jar` with `d8`, push it to `/data/local/tmp`, and run:

```sh
adb shell CLASSPATH=/data/local/tmp/clip.jar app_process / PhoneClipboard get        # answers in base64
adb shell CLASSPATH=/data/local/tmp/clip.jar app_process / PhoneClipboard set <base64>
```

**The Windows app.** Run it with `station.py run`. In Ubuntu, run `tests/clipboard/engine.py <link>` in place of the Host, and type `on`, `off`, `text something` or `size 60000`.

## Try shared files on one PC

`HESPER_FILES_TEST` names the folder to share, and makes the page listen on this PC only. Without it, the page needs Tailscale.

```powershell
$env:HESPER_FILES_TEST = "$env:TEMP\hesper-files"; cargo run -p hesper-host
```

## Install window

Runs both install windows and the two installer programs with pretend packages, outside the screen. It never asks for administrator rights, so that step needs a real installation. `-Pictures <folder>` saves what it looked like.

```powershell
powershell -ExecutionPolicy Bypass -File tests\installer\run.ps1
```
