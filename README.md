<p align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="logo/png/hesper-wordmark-light.png">
  <img src="logo/png/hesper-wordmark-navy.png" alt="Hesper" width="320">
</picture></p>

**Your own computer, from wherever you are.** Hesper turns a powerful Windows PC you already own into a private workstation: your desktop, your games and your files, on the device you carry.

> **Alpha 0.1, not ready for daily use.** It works best on home Wi-Fi. Weak mobile connections still give a bad picture. [The roadmap](docs/ROADMAP.md) says exactly what works and what doesn't.

Made by EOSIA, which builds knowledge infrastructure. Knowledge needs a computer, and the powerful one is often in another room.

## What it does

**Used with a real phone:** the whole Windows desktop at 1080p and 60 fps at home, the games and apps you choose, quality that follows the connection, touch control with zoom and a key bar, pairing from one page, live delay and quality, and our own Android app.

**Built, tested only in our lab:** the Windows app, Xbox controllers with rumble, 120 fps, several screens, shared clipboard and files, automatic reconnection, wake-up at set times, a home-screen widget, and Arabic.

## How it follows your connection

The aim is a picture that keeps moving when the connection gets worse. Hesper watches **both delay and lost frames**, and changes the video bitrate while you stream. When there is very little room, it sends fewer frames, and then a smaller picture, to keep it clear and moving. You never choose a number.

## How it is made

| Part | What it is |
| --- | --- |
| **Hesper Host** (`apps/host`, `crates/`) | Our own Rust program: bitrate control, connection path, hardware checks, diagnostics, session history and the interface |
| **Engine** (`engine/`) | [Sunshine](https://github.com/SunshineStream/Sunshine) at a fixed version, with [our patches](engine/patches), so that the Host can steer it |
| **Client** | Our apps for Android (`client/android/`) and Windows (`client/windows/`), built from [Moonlight](https://moonlight-stream.org). On other devices, Moonlight itself works |
| **Private network** | [Tailscale](https://tailscale.com): encrypted, with no open ports on your router |

## Install

There is no ready-made download yet, only the source. To build the packages, start with [the engine](engine/README.md), [the Android app](client/android/README.md) or [the Windows app](client/windows/README.md).

## Build and test

On Windows, with [Rust](https://rustup.rs):

```powershell
cargo test --workspace
cargo run -p hesper-host -- doctor
```

## Help us

Try it, break it, and [open an issue](https://github.com/MohamedChaibMyQCM/hesper/issues). Say which devices and which kind of connection you used. Tests on weak connections and with real controllers help most.

Found a security problem? Please don't open an issue: [report it privately](docs/SECURITY.md).

## Documents

[Specification](docs/SPEC.md) · [Roadmap and status](docs/ROADMAP.md) · [Architecture](docs/ARCHITECTURE.md) · [Protocol](docs/PROTOCOL.md) · [Security](docs/SECURITY.md) · [Testing](docs/TESTING.md) · [Decisions](docs/adr/) · [First test results](docs/test/RESULTS.md) · [Brand](docs/BRAND.md)

## Licence

[GPL-3.0](LICENSE), because the engine is built from Sunshine. The Hesper name and logo are not covered by that licence. See [NOTICE](NOTICE.md).

Hesper is not made or endorsed by the Sunshine, Moonlight or Tailscale teams.
