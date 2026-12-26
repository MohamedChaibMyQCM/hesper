# Roadmap and status

Updated 26 December 2026. "Tested" says exactly what was tested.

## Now: Alpha 0.1

| # | Alpha 0.1 needs | Status |
| --- | --- | --- |
| 1 | Install the Host on the Legion | **Not done.** Plain Sunshine and Tailscale are installed. Ours has no installer yet |
| 2 | Detect the RTX 5070 and its codecs | **Partly.** The card, the screen and which chip draws it are detected. Codecs are chosen by the engine and not shown yet |
| 3 | A Client on another device | **Works** with Moonlight on Android |
| 4 | Pair securely | **Works** (Sunshine and Moonlight) |
| 5 | Connect over another network | **Works.** Tested once on mobile data, through a relay |
| 6 | Desktop at 1080p, 60 fps | **Works at home.** Not on mobile data yet: 20 to 35 fps, before our bitrate control |
| 7 | Mouse, keyboard and sound | Part of Sunshine and Moonlight. Not measured |
| 8 | Live figures and connection type | **Built.** Tested with a simulated stream only |
| 9 | Recover after an interruption | **Partly.** The Host shows it. Moonlight must be reopened by hand |
| 10 | Keep moving on mobile data | **Built, not proven.** The controller passes seven simulated networks. The patched engine has not run yet |

**Next step:** compile the patched engine, install it on the Legion, and repeat the mobile data test.

## After that

| Phase | What | Status |
| --- | --- | --- |
| 0. Research | Prototype, measurements, decisions | Done, except encoder tests on the patched engine |
| 1. Host | Host app, page, diagnostics, history | Built. Missing: installer, starting with Windows, tray icon |
| 2. Remote and adaptive | Path detection, real-time bitrate | Built, waiting for the real test |
| 3. Client | Our own app, from Moonlight | Not started |
| 4. Games | RTX encoding when Intel draws the screen, 120 fps, controllers | Not started. The RTX reached 86 fps at 2560 x 1600 in a separate test |
| 5. Work | Virtual display, clipboard, files, several screens | Not started |
| 6. Release | Signed installers, updates, licence and patent check, security review | Not started |

The full plan is in [the specification](SPEC.md), section 21.
