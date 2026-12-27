# Streaming engine

The Hesper engine is [Sunshine](https://github.com/SunshineStream/Sunshine) (GPL-3.0) at the exact version in `SUNSHINE_COMMIT`, with the patches in `patches/` applied in order. We keep patches instead of a copy, so our changes stay small, visible and easy to move to a newer Sunshine.

| Patch | What it does |
| --- | --- |
| 0001 | Adds the Hesper link: reports delay, lost frames and data sent, and changes the bitrate inside the running encoder |
| 0002 | Quick Sync HEVC: holds low bitrates instead of running away ([measurements](../docs/test/ENCODERS.md)) |
| 0003 | Only a test: changes the bitrate on a real NVIDIA encoder, and is skipped on a PC without one |
| 0004 | Adds pairing to the link: which devices wait and which are paired, and accept, refuse or remove one |
| 0005 | Sends fewer, clearer frames when the Host asks. Counts a request for a fresh picture as a lost frame. On Linux, an optional link for tests |
| 0006 | Changes the picture size inside a running stream, for Clients that can follow it. Uses less for sound on a weak connection |
| 0007 | Shares copied text with the Client |
| 0008 | Removes code that is not open source from the Windows engine, and uses Windows' own mouse, keyboard, touch and pen input. Controllers use ViGEmBus ([why](../docs/LICENCES.md)) |
| 0009 | Tells the Host which screens can be streamed, and switches to another one during a stream |
| 0010 | Tells the Host which apps devices may start, and lets an administrator add or remove one |
| 0011 | Measures the delay ten times a second. Before, it was almost never measured again during a stream. Ignores answers that are older than their question |
| 0012 | Only a test: plays controllers through the real Windows driver and reads them as a game does. Skipped on a PC without ViGEmBus |
| 0013 | Does not flood a weak connection: spreads out a picture that is too large for the bitrate, and sends one fresh picture at a time after a loss |
| 0014 | Tells the Host how long a device has been silent, so it does not take silence for a good connection |
| 0015 | Chooses the bitrate itself while no Host is there, for example before anyone signs in |
| 0016 | Tells paired devices this PC's Tailscale address, so they find it away from home |
| 0017 | Accepts 5 pictures a second and 100 kbps, for a connection where everything waits in a queue |
| 0018 | Counts repair data in the bitrate, so that a stream no longer sends more than its target, and reports picture data apart |
| 0019 | Starts programs marked "Run as administrator", with normal rights. Windows refused them before |

**Encoders that can change bitrate while streaming:** Intel Quick Sync, NVIDIA NVENC and x264. Others keep a fixed bitrate, and the engine says so.

## Build

In an MSYS2 UCRT64 shell, with Node.js, uv, Python 3.14 and the .NET SDK installed on Windows:

```sh
pacman -S --needed $(cat engine/packages.txt)
bash engine/prepare.sh build/sunshine
bash engine/build.sh build/sunshine
cd build/sunshine/build && cpack -G WIX    # makes cpack_artifacts/Sunshine.msi
```

If the compiler reports "Invalid argument" while reading files, run it again with `JOBS=10`. That happened on the Legion with 34 files at once.

On a slow connection, run `engine/fetch-deps.sh` first and pass the options it prints to `engine/build.sh`. GitHub Actions uses the same scripts (`.github/workflows/engine.yml`).

## Move to a newer Sunshine

1. Put the new commit in `SUNSHINE_COMMIT`.
2. Run `engine/prepare.sh`. If a patch fails, fix it there and export it again with `git format-patch`.
3. Let the engine workflow build and test it before merging.

**Updates.** Our build switches off Sunshine's own update check, so it can't offer to replace the Hesper engine with plain Sunshine.
