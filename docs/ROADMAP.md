# Roadmap and status

Updated 26 December 2026. "Tested" says exactly what was tested.

## Now: Alpha 0.1

| # | Alpha 0.1 needs | Status |
| --- | --- | --- |
| 1 | Install the Host on the Legion | **Installed** over plain Sunshine, which kept its paired device and settings ([results](test/RESULTS.md#first-real-installation-26-december-2026-1618)) |
| 2 | Detect the RTX 5070 and its codecs | **Works.** The page and `doctor` show each chip, what it can encode, and which one draws the screen |
| 3 | A Client on another device | **Works** with Moonlight on a real phone. Our own Android app is tested on an emulated phone only. Our Windows app is tested on the Legion against a Linux test PC, not yet from a second computer |
| 4 | Pair securely | **Works** from Hesper's own page, without Sunshine's page or password. Tested with the real engine and both our apps (the phone emulated), not yet with the installed service ([results](test/RESULTS.md#pairing-from-hespers-page-26-december-2026-0700)) |
| 5 | Connect over another network | **Works.** Tested once on mobile data, through a relay |
| 6 | Desktop at 1080p, 60 fps | **Works at home.** Not on mobile data yet: 20 to 35 fps, before our bitrate control |
| 7 | Mouse, keyboard and sound | Part of Sunshine and Moonlight. Not measured |
| 8 | Live figures and connection type | **Works** with real streams from our engine on a Linux test PC. Not yet with the Windows engine |
| 9 | Recover after an interruption | **Works in our apps.** They reopen the stream by themselves, tested against plain Sunshine, on an emulated phone and on Windows ([Windows results](test/RESULTS.md#the-hesper-windows-app-26-december-2026-0730), [Android results](test/RESULTS.md#the-hesper-android-app-26-december-2026-0645)). Not tested on a real phone, or when the phone changes network |
| 10 | Keep moving on mobile data | **Works in the lab.** Real video from our engine on a Linux test PC, through a connection cut from 40 to 5 Mbps: moving again after about 1.5 seconds, then about 29 fps. On 1.5 Mbps Hesper also sends a smaller picture, and both apps follow it ([results](test/RESULTS.md#a-smaller-picture-on-a-very-weak-connection-26-december-2026-0900)). A fixed bitrate froze until the connection returned ([results](test/RESULTS.md#real-video-through-a-weak-connection-26-december-2026-0830)). **On real mobile data,** through a relay: 0.1% lost and a steady 30 fps for 84 seconds, until the phone stopped answering ([results](test/RESULTS.md#real-mobile-data-with-hesper-26-december-2026-1625)) |

**Next step:** open the laptop lid and run the [stream test](TESTING.md#stream-this-pc-to-itself). Then repeat the mobile data test with a real phone.

## After that

| Phase | What | Status |
| --- | --- | --- |
| 0. Research | Prototype, measurements, decisions | Done. Bitrate changes are tested on the real Intel and NVIDIA encoders |
| 1. Host | Host app, page, diagnostics, history | Built, with pairing, a list of what happened, a tray icon, keeping the PC awake while plugged in, a problem report, and an install script that also starts it with Windows. The script was run once, on the Legion |
| 2. Remote and adaptive | Path detection, real-time bitrate, frame rate, picture size and sound | Works in the lab, also from the Windows engine with the Intel chip ([results](test/RESULTS.md#controllers-a-wrong-delay-and-arabic-apps-26-december-2026-1400)), waiting for the real test between two devices. Both apps choose HEVC by themselves if the device can play it. Hesper says so when H.264 is used on a slow connection, but does not change the codec during a stream |
| 3. Client | Our own app, from Moonlight | [Android](../client/android/README.md): built and tested on an emulated phone, with new finger control after the first user found Moonlight's very bad ([results](test/RESULTS.md#finger-control-on-the-phone-26-december-2026-1650)). No signed release. [Windows](../client/windows/README.md): built and tested on one PC, with an installer that needs no administrator rights ([results](test/RESULTS.md#installer-checked-without-installing-26-december-2026)). Not signed |
| 4. Games | RTX encoding, 120 fps, controllers | **RTX encoding is prepared** through the virtual screen (see 5), not tried yet. While the laptop's own screen is used, Intel draws it and Intel encodes. The RTX encoder obeys our bitrate control. **120 fps works in the lab** ([results](test/RESULTS.md#approved-apps-and-120-frames-a-second-26-december-2026-1115)), not yet with the Windows engine. **Controllers work in the lab** ([results](test/RESULTS.md#controllers-a-wrong-delay-and-arabic-apps-26-december-2026-1400)): every button and rumble, through a real stream to Linux, and separately through the real Windows driver. Not yet with a real controller or a stream to Windows. Windows gets Xbox 360 and PlayStation 4 types only. The RTX reached 86 fps at 2560 x 1600 in a separate test |
| 5. Work | Virtual display (also needed to stream with the lid closed), clipboard, files, several screens | **The shared clipboard works in the lab,** both ways, with both apps ([results](test/RESULTS.md#copy-and-paste-between-devices-26-december-2026-0930)). **Sending and getting files works on one PC,** through one shared folder and the browser ([results](test/RESULTS.md#shared-files-26-december-2026-1015)). Not tried between two devices yet. **Several screens work in the lab:** Hesper's page switches the stream from one to another ([results](test/RESULTS.md#several-screens-and-the-virtual-screen-26-december-2026-1101)). **The virtual screen for a closed lid is built, not tried:** its driver needs administrator approval |
| Approved apps (FR-005) | Choose what a device may start | **Works with the real Windows engine** ([results](test/RESULTS.md#approved-apps-and-120-frames-a-second-26-december-2026-1115)): programs and Steam games are added and removed on Hesper's page. Starting one from a device needs a screen, so that was not tried. Microsoft Store apps are not included |
| Power (FR-012) | Wake-up from sleep, recovery after a restart | **Built, partly tested** ([results](test/RESULTS.md#sleep-wake-up-and-restarts-26-december-2026-1043)). The PC can stay awake all day or at set times and wakes itself for them, and Tailscale can connect before sign-in. No real sleep or restart was tried. Hesper itself still starts when you sign in; before that the engine streams with a fixed bitrate |
| Arabic | Right to left, in the brand's Arabic font | **Works on both pages** ([results](test/RESULTS.md#arabic-and-a-second-security-review-26-december-2026-1145)). A native reader should check the wording. The tray menu and both apps speak it too ([results](test/RESULTS.md#controllers-a-wrong-delay-and-arabic-apps-26-december-2026-1400)). The installers are still English |
| 6. Release | Signed installers, updates, licence and patent check, security review | [Licences](LICENCES.md) are checked and the texts are in each package. Video patents need a lawyer. Two internal security reviews are done; an outside one is not. **Signed updates with a way back are built,** and tested without the real installer ([results](test/RESULTS.md#updates-26-december-2026-1035)). They need the [release key](RELEASING.md) and a public repository. A Windows signature is not started |

The full plan is in [the specification](SPEC.md), section 21.
