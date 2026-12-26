# Roadmap and status

Updated 26 December 2026. "Tested" says exactly what was tested.

## Now: Alpha 0.1

| # | Alpha 0.1 needs | Status |
| --- | --- | --- |
| 1 | Install the Host on the Legion | **Ready, not installed.** The package is built. Installing it needs administrator approval |
| 2 | Detect the RTX 5070 and its codecs | **Works.** The page and `doctor` show each chip, what it can encode, and which one draws the screen |
| 3 | A Client on another device | **Works** with Moonlight on a real phone. Our own Android app is tested on an emulated phone only. Our Windows app is tested on the Legion against a Linux test PC, not yet from a second computer |
| 4 | Pair securely | **Works** from Hesper's own page, without Sunshine's page or password. Tested with the real engine and both our apps (the phone emulated), not yet with the installed service ([results](test/RESULTS.md#pairing-from-hespers-page-26-december-2026-0700)) |
| 5 | Connect over another network | **Works.** Tested once on mobile data, through a relay |
| 6 | Desktop at 1080p, 60 fps | **Works at home.** Not on mobile data yet: 20 to 35 fps, before our bitrate control |
| 7 | Mouse, keyboard and sound | Part of Sunshine and Moonlight. Not measured |
| 8 | Live figures and connection type | **Built.** The real engine and the Host connect. Figures tested with a simulated stream only |
| 9 | Recover after an interruption | **Works in our apps.** They reopen the stream by themselves, tested against plain Sunshine, on an emulated phone and on Windows ([Windows results](test/RESULTS.md#the-hesper-windows-app-26-december-2026-0730), [Android results](test/RESULTS.md#the-hesper-android-app-26-december-2026-0645)). Not tested on a real phone, or when the phone changes network |
| 10 | Keep moving on mobile data | **Built, not proven.** The controller passes seven simulated networks. The patched engine compiles, starts and accepts the Host, but has not streamed a picture yet |

**Next step:** open the laptop lid and run the [stream test](TESTING.md#stream-this-pc-to-itself). Then install the package on the Legion and repeat the mobile data test.

## After that

| Phase | What | Status |
| --- | --- | --- |
| 0. Research | Prototype, measurements, decisions | Done. Bitrate changes are tested on the real Intel and NVIDIA encoders |
| 1. Host | Host app, page, diagnostics, history | Built, with pairing, a tray icon, keeping the PC awake while plugged in, a problem report, and an install script that also starts it with Windows. The script has not been run |
| 2. Remote and adaptive | Path detection, real-time bitrate | Built, waiting for the real test |
| 3. Client | Our own app, from Moonlight | [Android](../client/android/README.md): built and tested on an emulated phone. No signed release. [Windows](../client/windows/README.md): built and tested on one PC. No installer |
| 4. Games | RTX encoding when Intel draws the screen, 120 fps, controllers | Not started, but the RTX encoder already obeys our bitrate control. The RTX reached 86 fps at 2560 x 1600 in a separate test |
| 5. Work | Virtual display (also needed to stream with the lid closed), clipboard, files, several screens | Not started |
| Power (FR-012) | Wake-up from sleep, recovery after a restart | Not started. Hesper starts when you sign in, not before |
| 6. Release | Signed installers, updates, licence and patent check, security review | Not started |

The full plan is in [the specification](SPEC.md), section 21.
