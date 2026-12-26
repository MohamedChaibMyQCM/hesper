<p align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="logo/png/hesper-wordmark-light.png">
  <img src="logo/png/hesper-wordmark-navy.png" alt="Hesper" width="320">
</picture></p>

**Your own computer, from wherever you are.** Hesper turns a powerful Windows PC you already own into a private workstation: your desktop, your games and your files, on the device you carry.

> **Status: early development.** Not ready for daily use. [The roadmap](docs/ROADMAP.md) says exactly what works and what doesn't.

## What makes it different

The picture keeps moving when the connection gets worse. Hesper watches **both delay and lost frames**, and changes the video bitrate while you stream. When there is very little room, it sends fewer frames, and then a smaller picture, so that it stays clear and keeps moving. You never choose a number.

## How it is made

| Part | What it is |
| --- | --- |
| **Hesper Host** (`apps/host`, `crates/`) | Our own Rust program: bitrate control, connection path, hardware checks, diagnostics, session history and the interface |
| **Engine** (`engine/`) | [Sunshine](https://github.com/SunshineStream/Sunshine) at a fixed version, with a small patch that lets the Host steer it |
| **Client** | Our apps for Android (`client/android/`) and Windows (`client/windows/`), built from [Moonlight](https://moonlight-stream.org). On other devices, Moonlight itself works |
| **Private network** | [Tailscale](https://tailscale.com): encrypted, with no open ports on your router |

## Install

Unpack the zip in your own Downloads folder and double-click `Install Hesper.cmd`. On the PC you want to reach, Windows asks for permission. There is no public release yet.

## Build and test

```powershell
cargo test --workspace
cargo run -p hesper-host -- doctor
```

## Documents

[Specification](docs/SPEC.md) · [Roadmap and status](docs/ROADMAP.md) · [Architecture](docs/ARCHITECTURE.md) · [Protocol](docs/PROTOCOL.md) · [Security](docs/SECURITY.md) · [Testing](docs/TESTING.md) · [Decisions](docs/adr/) · [First test results](docs/test/RESULTS.md) · [Brand](docs/BRAND.md)

## Licence

[GPL-3.0](LICENSE), because the engine is built from Sunshine. The Hesper name and logo are not covered by that licence. See [NOTICE](NOTICE.md).

Hesper is not made or endorsed by the Sunshine, Moonlight or Tailscale teams.
