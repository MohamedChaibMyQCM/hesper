# Streaming engine

The Hesper engine is [Sunshine](https://github.com/SunshineStream/Sunshine) (GPL-3.0) at the exact version in `SUNSHINE_COMMIT`, with the patches in `patches/` applied in order. We keep patches instead of a copy, so our changes stay small, visible and easy to move to a newer Sunshine.

| Patch | What it does |
| --- | --- |
| 0001 | Adds the Hesper link: reports delay, lost frames and data sent, and changes the bitrate inside the running encoder |

**Encoders that can change bitrate while streaming:** Intel Quick Sync, NVIDIA NVENC and x264. Others keep a fixed bitrate, and the engine says so.

## Build

GitHub Actions builds it (`.github/workflows/engine.yml`). To build it yourself you need MSYS2 with the packages listed there:

```sh
engine/prepare.sh build/sunshine
```

Then follow Sunshine's own build steps in that folder.

## Move to a newer Sunshine

1. Put the new commit in `SUNSHINE_COMMIT`.
2. Run `engine/prepare.sh`. If a patch fails, fix it there and export it again with `git format-patch`.
3. Let the engine workflow build and test it before merging.

**Updates.** Our build switches off Sunshine's own update check, so it can't offer to replace the Hesper engine with plain Sunshine.
