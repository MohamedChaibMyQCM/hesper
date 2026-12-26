# Notices

| Work | Licence | How Hesper uses it |
| --- | --- | --- |
| [Sunshine](https://github.com/SunshineStream/Sunshine) | GPL-3.0 | The streaming engine, modified. Our changes are in `engine/patches/`, each with its date |
| [Moonlight](https://github.com/moonlight-stream) | GPL-3.0 | The Android app is Moonlight for Android and the Windows app is Moonlight for PC, both modified. Our changes are in `client/android/patches/` and `client/windows/`, each with its date. On other devices, Moonlight is unchanged and installed separately |
| [Tailscale](https://github.com/tailscale/tailscale) | BSD-3-Clause | The private network, unchanged and installed separately |
| Hanken Grotesk, IBM Plex Sans Arabic | SIL OFL 1.1 | Interface and brand type |

Sunshine includes further components under their own licences; they stay in its source tree and packages. The Windows app also ships Qt (LGPL-3.0), FFmpeg, SDL, OpenSSL and the other libraries of `moonlight-qt-deps`. Rust dependencies are listed in `Cargo.lock`.

**Before the first public release:** a full licence audit of the engine package and the apps, including FFmpeg and video patents (specification 18).

**Name and logo.** "Hesper" and the Hesper logo belong to EOSIA. GPL-3.0 covers the code, not the name or the logo. If you publish a changed version, please give it another name.
