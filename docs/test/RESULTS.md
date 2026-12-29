# Test results, 26 December 2026

**Status: the first real stream worked, on home Wi-Fi.** Test 1 is partly done: about 1.5 minutes, not 5. Test 3, on mobile data, ran for 2 minutes 20 seconds: it connected, but a fixed 20 Mbps was too much. Tests 2, 4 and 5 are still to do. The open or closed choice is still open.

## First stream: Legion to an Android phone, home Wi-Fi

Sunshine to Moonlight, 1080p, 60 fps requested, HEVC, about 15 Mbps of video. Session from 04:05:42 to 04:07:16. The numbers are 17 readings, one every 2 seconds, from Moonlight's overlay in a 34-second screen recording.

| Measure | Result |
| --- | --- |
| Frames lost on the network | 0.00% in every reading |
| Network delay | 5 to 9 ms, mostly 7 |
| PC capture and encoding, average | 6 to 14 ms, mostly 8 to 9. Highest single peak: 36.6 ms |
| Phone decoding | 3.6 to 4.6 ms |
| Frame rate | 57 to 60 fps in the fastest readings; 26 to 50 in others |

- Network, PC and phone decoding add up to roughly 20 ms. This leaves out touch input and the phone's screen, so the delay you feel is higher.
- Lower frame rates are at least partly normal: Sunshine sends fewer frames when little on the screen changes. This recording can't separate that from real slowdowns.
- **The stream did not use Tailscale.** Tailscale had carried no data to the phone, so Moonlight used the local Wi-Fi. Tailscale is still untested.
- The Intel chip encoded, not the RTX. The recorder was not running, so there are no PC load or heat figures.
- Sunshine installed "Steam Streaming Speakers", a virtual sound device, on the PC when the stream started.

## Second stream: phone on mobile data

Same settings: 1080p, 60 fps, HEVC, about 15 Mbps of video, Intel encoder. Session from 04:11:29 to 04:13:49. 18 readings from a 61-second screen recording.

| Measure | Mostly still screen | Video playing |
| --- | --- | --- |
| Frames lost on the network | 0% | Mostly 45 to 65%, highest 65% |
| Frame rate | 42 to 60 fps | Mostly 20 to 35 fps |
| Network delay | 62 to 68 ms | 64 to 76 ms |
| PC capture and encoding, average | 7 to 9 ms | 6 to 22 ms |
| Phone decoding | 4 to 5 ms | 4 to 5 ms |

- Moonlight warned "Slow connection to PC, reduce your bitrate". Nothing reduced it automatically.
- **Delay barely rose while frames were being lost.** A controller must watch loss as well as delay.
- Home upload measured 38 to 44 Mbps just after the test, so it was probably not the limit. The relay or the mobile connection is more likely.
- **The whole stream went through a Tailscale relay:** all 82 recorder samples. The path became direct at 04:14:05, 16 seconds after the stream ended. The phone may have been back on home Wi-Fi by then, so this does not prove that mobile data can connect directly.
- So this test can't separate the two suspects: the relay's limit and the mobile connection's limit.
- The PC was not working hard: CPU 13% on average, RTX unused and 57 °C at most, never slowed by heat.
- Sunshine logged 62 failed sends in the second before the client connected, and none after. Cause unknown.

**Result:** real-time adaptive bitrate became a core requirement of Hesper (specification, 6.5).

## Installed

Sunshine 2026.914.233613 and Tailscale 1.106.6. Both files matched their official SHA-256 and had valid signatures. Both services run.

## Findings

| Check | Result |
| --- | --- |
| Encoder Sunshine chose | **Intel Quick Sync, H.264 and HEVC.** It rejected the RTX: "Encoder [nvenc] is not supported on this GPU" |
| Why | The screen runs on the Intel chip, and Sunshine captures and encodes on the chip that drives the screen |
| AV1 in Sunshine now | Not available: this Intel chip can't encode it |
| Network type | Good sign for a direct connection: UDP works, and the router keeps the same port mapping for different destinations |
| Nearest Tailscale relay | Madrid, 29.5 ms. Paris is 42.1 ms |
| Sunshine setup page | Password set by the owner; the page now refuses visitors without it |

## Encoding the real screen, 2560 × 1600, HEVC, 30 Mbps

Measured with ffmpeg, not Sunshine. Short runs on a mostly still desktop. No picture was saved.

| Route | Asked for 60 fps, 15 s | Asked for 120 fps, 15 s |
| --- | --- | --- |
| Intel captures, copied through memory, Intel encodes | 57 fps | Not run |
| Intel captures, copied to the RTX, RTX encodes | 58 fps | 86 fps |
| Intel captures and encodes, no copy | **Stopped after 248 frames** | Only a 2-second run: 68 fps |

- Averages include start-up time, so 60 fps looks reachable with both chips. The RTX route did not reach 120 fps this way.
- The no-copy failure happened at the same frame, 248, in both runs that lasted long enough. The same Intel encoder ran for 15 seconds when the picture was copied first. So the fault looks tied to the no-copy route in ffmpeg, not to the Intel encoder. The exact cause is unknown, and it says nothing about Sunshine.

## Sunshine over Tailscale

From this PC, Sunshine answered on its Tailscale address: its four TCP ports opened and it reported itself free, with no paired client. This does not prove that another device can reach it, and no video was sent.

## What it means for Hesper

- The RTX can encode a screen shown by the Intel chip if the picture is copied across first. Sunshine did not do this here. Laptops with two graphics chips are common, so Hesper should handle this case itself. The specification's phase 0 should test it.
- For the Sunshine tests, there are two fair options: test as it is now, on Intel; or switch the laptop to its RTX-only display mode, if it has one, and restart.

## Still to do

1. Repeat test 3 at 720p, 60 fps and 5 Mbps, to see whether the bitrate was too high for this route. If the path is direct, also repeat it at 20 Mbps, to see how much the relay cost.
2. Test 4, `away-drop`: lose the connection for 20 seconds, then return.
3. Test 2, `home-game`: a game with a controller.
4. Test 5, `lock-screen`: Win + L, then try to sign in from the phone.

## The Hesper engine on the Legion, 26 December 2026, 05:15

| Check | Result |
| --- | --- |
| Compiles, with warnings treated as errors | Yes |
| Engine tests for our link, NVENC and streaming | 62 passed, including bitrate changes on the RTX. The full Sunshine test suite was not run |
| Starts next to the installed Sunshine | Yes, on its own ports |
| The real Host connects to the real engine | Yes |
| Streams a picture | **Not tested.** Windows refused the capture (0x80070005) because no screen was on |
| Installer | Built, not installed |

**Found on the way:** without a real screen, Windows still lists a placeholder of 2560 x 1600, so the Host said everything was fine. It now recognises the placeholder and says that no screen is on.

## The Hesper Android app, 26 December 2026, 06:45

Tested on an emulated Android 15 phone with 16 KB memory pages, streaming a moving picture from plain Sunshine on a small Linux PC with a virtual screen. This tests the app, not our Host, our engine or a real network.

| Check | Result |
| --- | --- |
| Finds a PC on the network, pairs, streams | Yes |
| Link cut for 4 seconds | The stream continued, with no message |
| Link cut for 26 seconds | "Connection lost" after 10 seconds. The picture came back about 7 seconds after the link did, with nobody touching the phone |
| Link stays cut | Stops after two minutes and says so |
| Back pressed, or app left, while it is looking | Ends, and does not come back by itself |
| Release version, optimised | Pairs, streams and reconnects |
| Unit tests | 10 passed, including choosing another address when the first is gone |

**Not tested:** a real phone, a real change from Wi-Fi to mobile data, sound quality, touch and controllers.

**Emulator flaw:** its network loses the last byte when a waiting connection closes, which breaks pairing and the start of a stream. The same request from Windows arrived whole. `tests/android/link.py` avoids this for streams; for pairing, use `adb reverse`.

## Pairing from Hesper's page, 26 December 2026, 07:00

The real Hesper engine and Host on the Legion, on separate ports, next to the installed Sunshine.

| Check | Result |
| --- | --- |
| Our Android app on an emulated phone: the request and its name appear on the page, the number is accepted, the app opens the PC | Yes |
| Wrong number | Refused, explained on the page, and the device can start again |
| Refuse a device, remove a paired one | It is no longer let in |
| A name of 5,000 characters with control characters | Cut and cleaned |
| 60 paired devices with very long names | The list is cut and the link survives |
| The number in the engine's log | Not there, even in the debug log |

**Found on the way:** a list that is too long left out the newest device, so it could not be removed. The newest now comes first.

**Not tested:** the engine as an installed Windows service, a person who is not an administrator, removing a device during a stream, and Moonlight on another system.

## The Hesper Windows app, 26 December 2026, 07:30

The app ran on the Legion. The picture came from a small Linux PC with a virtual screen and plain Sunshine, at 1280 x 720, 30 fps. The Legion's own screen was off.

| Check | Result |
| --- | --- |
| Pair with plain Sunshine | Works |
| Pair from the app's window with the Hesper engine, answered through Hesper's page | Works. The page shows the computer's name, and the app's window is in French |
| Stream | About 30 frames per second received, decoded and drawn, none lost |
| Cut the link for 20 seconds | The app says "Connection lost. Looking for your PC…". The picture was back within 15 seconds of the link returning, twice |
| Press Esc while it looks | It stops. The first version left an empty screen when started from the command line. Fixed |
| Leave the link down for more than two minutes | It gives up and says so |
| Servers contacted at start | None outside. Only the PCs on the local and private network |

**Not tested:** a second computer, a real network change, reopening a stream started from the app's window, full screen, hardware decoding, sound by ear, controllers, and the bitrate control, which needs a picture from the Hesper engine.

## Real video through a weak connection, 26 December 2026, 08:30

The first pictures streamed by our own engine. It ran on a Linux test PC inside the Legion, with a virtual 1080p screen, H.264 on the processor, and moving noise that is hard to compress. The Host was the real Windows program. The connection carried 40 Mbps, dropped to a lower speed from second 25 to 60, and returned. It added 60 ms of delay and threw away what did not fit, like the mobile relay in the second test. The Client allowed 15 Mbps.

**Frames a second that arrived**

| Connection drops to | Setting | First 3 seconds | Rest of the weak period | After it returned |
| --- | --- | --- | --- | --- |
| 5 Mbps | Fixed bitrate | 2.7 | **0** | 60 |
| 5 Mbps | Hesper | 24.0 | **28.9** | 52.5 |
| 5 Mbps | Hesper, every frame kept | 25.7 | 57.4 | 60 |
| 2 Mbps | Fixed bitrate | 2.0 | **0** | 60 |
| 2 Mbps | Hesper | 2.7 | **27.8** | 40.1 |

With 30 frames a second, 30 is all of them. The first seconds still contain frames from before the drop. With 5 Mbps the picture moved again after about 1.5 seconds, and full bitrate was back 9 seconds after the connection returned.

**This test found three faults that the simulations had missed. All are fixed.**

- **Loss was invisible when almost nothing arrived.** Moonlight then only asks for a fresh picture, up to 40 times a second, and we did not count that. The Host saw 0% loss and raised the bitrate, so the picture was gone for 16 seconds.
- **Coming back took over 20 seconds,** because the old limit was remembered after it had clearly been passed.
- **A simple moving picture stayed at 30 fps for good,** even on a perfect connection, because it never used enough bitrate to prove there was room.

**Limits of this test.** One run per line. Not the Windows engine or its encoders, not a real mobile connection. Nobody looked at the picture: whether 30 clearer frames really look better than 60 is not measured. Losses still happen when Hesper tests for more room, 4% of frames at 5 Mbps. At 2 Mbps they were 24% in total, mostly in the first seconds.

## A smaller picture on a very weak connection, 26 December 2026, 09:00

The same test PC and method as above, with the connection cut to 1.5 Mbps. By our rule that is too little for a clear 1080p picture even at 30 frames a second, so Hesper now also makes the picture smaller. The bitrate can go down to 500 kbps.

**Measured with the test Client, without sound**

| Moment | What happened |
| --- | --- |
| First 5 seconds after the cut | Almost no pictures. 242 frames missing |
| Seconds 6 to 10 | 1080 to 720 to 540 lines, then 15 frames a second |
| Rest of the weak period, 25 seconds | 540 lines at 15 frames a second, nothing lost, except 3 seconds in which Hesper tried 30 frames and lost 32 of them |
| Connection returned | 1080 lines after 20 seconds, 60 frames a second after 26 seconds |

**In the real apps, with sound**

| App | Sizes it followed | Pictures in the weak period |
| --- | --- | --- |
| Windows, decoding on the processor | 1080, 720, 540 and back | Moving and complete |
| Windows, decoding on the graphics card | 1080, 720, 540, 720. Stopped before 1080 returned | Moving and complete |
| Android, on an emulated phone | 720, 360, 720 | Moving and complete |

**Four faults found by using the real apps. All are fixed.**

- **Sound took most of the connection.** It used about 0.9 of the 1.5 Mbps, so 30 to 50% of the frames were lost and the Windows app froze. The engine now lowers the sound too, and after the first seconds the loss was 0% in the same test.
- **The lowest bitrate was too high.** 1,000 kbps really sent up to 1,700 with repair data.
- **30 small frames a second still cost too much,** because each frame needs a few whole packets. There is now a last step of 15.
- **The Windows app made new decoders in an endless loop** when it used the graphics card, because it compared the first picture with its own test picture.

**Limits of this test.** One or two runs each. Not the Windows engine streaming, not a real phone or a real mobile connection. Nobody listened to the lower sound. The return to full quality is slow, 20 to 26 seconds, because Hesper remembers the old limit. A cut from 40 to 1.5 Mbps still means about 5 seconds almost without pictures.

## Copy and paste between devices, 26 December 2026, 09:30

Text copied on one side can now be pasted on the other during a stream. Tested with our engine on the Linux test PC. The real Host ran on Windows, in a hidden session with its own clipboard.

| Case | Android app with the Host | Windows app with a stand-in for the Host |
| --- | --- | --- |
| Both directions, with accents, Arabic, an emoji and several lines | Works | Works |
| Longest text, 65,536 bytes | Identical. PC to phone took about 3.5 seconds, including our slow way of looking | Sent whole. Received 60,000 bytes |
| One byte more | Not sent; the old text stays | Not sent |
| Marked as private on the phone | Not sent | Not tested here. The Host has its own test for the same marks |
| Sharing off | Nothing passes, either way | Nothing passes, either way |
| On again | Only what is copied from then on | Only what is copied from then on |
| On a connection of 1.5 Mbps | Both ways within 2 seconds, no frames lost at that moment | Not tested |

**Three faults found by the tests. All are fixed.**

- **Switching sharing on again sent what had been copied while it was off.** Now it doesn't.
- **The Windows app noticed a new text only when its window got the focus.** It now looks at the Windows clipboard itself.
- **On Hesper's page, a switch could jump back for a moment** after a change, when an older answer arrived late.

**Limits of this test.** Not with the Windows engine streaming, not on a real phone, and not the Windows app together with the real Host. Pictures and files are not shared.

## Engine without the proprietary input code, 26 December 2026, 09:45

After [patch 0008](../../engine/README.md), on the Legion with its screen off:

- **Files compiled into the engine under a licence that is not open source:** 4 before, 0 now.
- **The engine's own tests:** 1,052 passed. 3 failed, and the same 3 fail without our patch, because they need an active screen. 16 were skipped.
- **Not tested:** real mouse, keyboard, touch or controller input through a stream to Windows. The mouse, keyboard, touch and pen code is unchanged from the library, but it runs from a new file.

## Shared files, 26 December 2026, 10:15

The real Host and a real browser (Chromium), both on the Legion. For the weak connection, a relay between them limited, cut and froze the traffic. Each file was compared by SHA-256.

| Case | Result |
| --- | --- |
| Join with the link from the QR code | Works. The code can't be used again |
| Send 419 MB, with accents and Arabic in the name | Identical, in 1.2 seconds on the same PC |
| Get the same file back | Identical |
| Hesper stopped after 1.1 of 2.5 GB, then started again | The page waited, then sent the file again from the start by itself. Identical |
| Connection cut for 6 seconds, then frozen for 48 seconds | Went on both times from where it stopped. 63 MB, identical |
| Empty file, and a name that is HTML | Both arrive. The name is shown as text |
| Remove the device, switch sharing off | The device is out, and the port is closed |

The attack cases are automatic tests: paths out of the folder, wrong and old codes, another website, another address, more bytes than announced, a device that is removed during a transfer.

**Limits of this test.** Not between two devices, not through Tailscale, not in the browser of a phone (Chrome on the test phone first asks to accept its terms), and not with the installed firewall rule. The speed limit during a stream has its own test, but was not measured with a real stream.

## Internal security review, 26 December 2026, 10:45

A second AI reader, who had not written the code, read everything that other devices, websites and Windows accounts can reach. At the same time the running program was flooded. This does not replace a review by an outside expert.

| Found | Who could do it | Now |
| --- | --- | --- |
| One request that promised a huge body could stop Hesper | Any device in the private network | Fixed, tested on the running program |
| One endless line filled the memory: 570 MB after 300 MB sent | The same | Cut off after 2 MB sent. Hesper stays at 15 MB |
| 3,000 half requests: 2,750 threads, 179 MB | The same | 28 threads, 14 MB. While it lasts, that address is kept out. Others should still get in, because the limit is for each address, but that was not tried |
| Slow requests could block sharing, also after it was switched off | The same | Fixed, tested |
| Hesper's own page could be blocked | Another account on the PC | Fixed, same server |
| While the engine was stopped, another program could take its place and receive copied text | Another account on the PC | Refused, tested on the running program |
| A device could start a file just after it was removed, or come back after a restart | A device that had been let in | Fixed. The first is tested, the second is too short a moment to test |
| A slow disk could freeze the page; shortcut files could make Windows contact another computer | A device that had been let in | Fixed. The names are tested, the slow disk is not |

The first five came from the library `tiny_http`, which has no such limits. Hesper now has its own small server, and one dependency less.

**After the change:** 122 automatic tests pass. All 12 pairing checks pass with our real Windows engine. 315 MB went both ways through a browser, identical. **Not tested:** the check of the engine's owner with the engine installed as a service.

**File speed during a stream,** measured for the first time, with a stand-in for the engine: 3 MB took 8.4 seconds to send and 11.4 to get while the picture adapted to a weak connection. Its exact share was not measured.

## Updates, 26 December 2026, 10:35

Real signatures, zip files, `tar` and PowerShell on the Legion, with throwaway keys. The installer inside the test packages only copies a version file.

| Case | Result |
| --- | --- |
| Install an update, go back, go forward again | Works, without a second download |
| The installer fails after it removed the old version | The version before is installed again |
| The installer says nothing, but the new version does not run | The same |
| Signed by another key, one byte changed, version in the signature changed | Refused. Nothing was changed |
| Real, but older or the same version | Refused |
| Signed for another kind of device, or with another version inside | Refused |
| Two updates at once | The second is refused |
| Our real package, signed for the test | Checked and unpacked. The Hesper in it starts and says its version |
| A signature made with `sign.ps1` and `rsign` | Accepted. A key that does not fit is noticed before publishing |
| Download over plain http, or from an address that does not exist | Refused, with a clear message |
| Our own release address | "There is no published release yet", which is right |

The installer runs with a clean set of variables. A test shows that it finds what it needs there, and nothing from the person's own folders.

**Not tested:** the whole way on an installed Hesper: Windows' question for permission, the real installer replacing the app and the engine, and Hesper opening again. That needs an administrator, a release key and a published release.

## Sleep, wake-up and restarts, 26 December 2026, 10:43

On the Legion, with a stand-in for Tailscale where a setting is changed.

| Case | Result |
| --- | --- |
| Network cards that may wake the PC | Cable and Wi-Fi, the same two that Windows' own `powercfg` lists |
| Set times, also past midnight | Windows accepts the wake-up time. It is right for every day of a year, tested in this PC's time zone only |
| Same start and end, or an empty time | Refused, with a clear message |
| Awake while streaming, also on battery and outside the set times | Yes (automatic test) |
| "Connect before sign-in" on and off | Works. If Tailscale refuses, the page says why |
| Wake-up signal | Complete, checked by receiving it on the same PC |
| A new start of Windows | Written down once in "What happened" (automatic test) |

**A mistake during this test:** the first run reached the real Tailscale instead of the stand-in. "Run unattended" was on for a moment, then off again as before.

**Not tested:** a real sleep and wake-up, by clock or by signal, a real restart, and streaming the Windows sign-in screen. They would have stopped other work on this PC. Many Wi-Fi networks don't pass the wake-up signal to a sleeping PC, so a cable is safer.

## Several screens and the virtual screen, 26 December 2026, 11:01

Real video from our engine on the Linux test PC with two screens: a busy one of 1920 x 1080 and a plain green one of 1280 x 720. The real Windows Host asked for the switch.

| Case | Result |
| --- | --- |
| Switch to the second screen, second 8 | Its picture arrives about 0.2 seconds later |
| Switch back, second 16 | The first picture is back about as fast |
| Frames lost in both switches | None. 3 or 4 frames were skipped each time |
| A screen that doesn't exist, or no stream | Refused, with a clear message |
| Chooser on Hesper's page | Works, on desktop and phone sizes |
| Our engine for Windows | Builds. Its 1053 passing tests include the new one. The same 3 tests as before fail |

**The virtual screen** was tried without its driver:

| Case | Result |
| --- | --- |
| The installer's step, with a stand-in for the driver | Works. It removes what it downloaded, and only administrators can change the settings folder |
| A download that is not the expected file | Refused. Nothing is installed |
| The address and the SHA-256 on GitHub | The file is there, and GitHub gives the same SHA-256 |
| When the virtual screen goes on and off | Right in automatic tests, also during a stream |

**Not tested:** installing the real driver, a stream with the lid closed, encoding on the RTX through the virtual screen, and switching screens with the Windows engine. They need an administrator.

## Approved apps and 120 frames a second, 26 December 2026, 11:15

**Apps,** with the real Windows engine, the real Host and a paired test device:

| Case | Result |
| --- | --- |
| Programs found on the Legion | 93, in 0.2 seconds |
| Allow three programs | The device sees them at once, next to the desktop |
| Remove them | The device sees only the desktop again |
| The same app twice, a command with arguments, removing the desktop | Refused, with a clear message |
| Other settings in the engine's list of apps | Kept (automatic test) |

**Not tested:** starting an approved app from a device, because no screen was on.

**120 frames a second,** 1920 x 1080, H.264, with our engine on the Linux test PC and `--fps 120 --kbps 40000`:

| Connection | Arrived |
| --- | --- |
| 40 Mbps, up to about 26 Mbps used | 120 frames a second, none lost |
| 40 Mbps, about 30 Mbps used | About 100, none lost. This test encodes on the processor, which is probably the limit |
| Drops to 5 Mbps | Moving again after about 2 seconds, then 30 a second |
| Back to 40 Mbps | 60 after 7 seconds, 120 allowed again after 14 |

The RTX and Intel encoders were not used here.

## Arabic and a second security review, 26 December 2026, 11:45

**Arabic.** A tool compares both pages, their scripts and the Host's messages with the translation: 406 sentences, none missing. Looked at in the browser on 1100 and 375 pixels wide, with a pretend stream and with the real Windows engine: nothing is cut off or runs over the side. The page for shared files was checked with sample answers. An AI wrote the Arabic; no native reader has checked it.

**Security review.** A second AI reader, without our conclusions, read the four newest parts: updates, wake-up, screens and approved apps. It ran no attack. All nine findings were right and are fixed:

| Found | Now |
| --- | --- |
| The settings folder of the virtual screen, directly on C:, could be prepared by another account, which could then trick the administrator's installer into deleting a file | The settings are in Program Files |
| The installer could run files that another account had changed | It stops if other accounts can change its folder. Tried with a protected folder, an open one, and one open file |
| Any account could block updates without the page saying why, or make it say "installing" for ever | The page gives the reason after 5 seconds, and "installing" ends after 15 minutes at most. A test holds the file |
| Allowing an app at the moment a device reads the list could crash the engine | The list is only changed by the part of the engine that reads it. Sunshine's own settings page still has this rare problem |
| On a PC in another language, the whole desktop was searched for programs | Only shortcuts right on it count, whatever its name. The page now also shows the file |
| "Windows does not answer" was taken for "no screen is on" | That round is skipped |
| A network drive that is away could freeze the list of programs | Programs on network drives are not offered |
| The installer could say "not installed" although the virtual screen was | It now warns about the last step only |
| Some shortcuts led to a picture, not a program | They are not offered |

After the changes: 160 Rust tests pass. The Windows engine passes 1055 tests, and the same 3 as before fail, because they need an active screen. The pairing and apps test passes. A real stream from our engine on the Linux test PC still starts and adapts. **Not tried:** the installer as administrator, the driver with its new settings folder, and the race in the engine itself.

## Controllers, a wrong delay and Arabic apps, 26 December 2026, 14:00

**Controllers.** No real controller was used. Our test program pressed the buttons as an app does.

| Test | Result |
| --- | --- |
| Real stream to the Linux test PC, 4 runs, with a weak period | All 11 buttons, the arrows, both sticks and both triggers arrived right, 30 rounds, none lost, even while about 70% of the frames were missing. Rumble came back |
| The Windows engine's own code with the real ViGEmBus driver, no stream | Windows' game interface saw every button, stick and trigger of an Xbox controller, its rumble, and that it was unplugged. A PlayStation 4 controller was recognised, with the right buttons |

**A wrong delay.** One of these runs fell from 15 to 0.5 Mbps on a good connection. There were two faults, and both are fixed:

- The engine almost never measured the delay again during a stream, so the Host took one old, high number for new evidence, again and again. It now measures ten times a second, and the Host wants a second look before it reacts.
- The network library sometimes counts a late second answer to a much older question. A trace showed delays of 1,857 and 1,936 ms, 100 ms after normal ones. Now no answer can count as older than its question. Before this, 4 of 5 traced runs had such a number. In 7 runs after it there was none, and the bitrate never fell while the connection was good.

The tests also got a router that keeps data waiting instead of dropping it, as many home routers do. The connection falls to 5 Mbps and returns. "Before" is one run, "after" is 2 or 3 runs with the final version:

| | Before, 400 ms waiting | After, 400 ms | After, 150 ms | After, dropped at once |
| --- | --- | --- | --- | --- |
| Lowest bitrate chosen | 0.5 Mbps | 1.7 to 1.9 Mbps | 2.4 to 2.7 Mbps | 1.8 to 2.4 Mbps |
| Pictures a second while slow | 20.5 | 27.6 to 28.8 | 27.5 to 28.3 | 26.9 |
| Missing frames while slow, after the first 3 s | 3.7% | 0% | 0 to 1.8% | 4.5 to 5.5% |
| Pictures a second in the 30 s after | 17.8 | 39.4 to 43.5 | 45.1 to 49.9 | 33.5 to 45.9 |

**Still weak:** in the first 3 seconds after a sudden drop, 46 to 67% of the frames are missing.

**The first stream from the Windows engine.** The laptop's screen was on, so this PC streamed its own screen to itself: 1080p at 60 pictures a second, encoded by the Intel chip in HEVC, with a moving picture in one corner. While the connection was good, 60.0 pictures a second arrived and none was missing. In the first 3 seconds after the drop to 5 Mbps 44% were missing, then 8%. The picture went to 720 and 540 lines and back to 1080 without a restart. The PC was in use during the second half and its screen was mostly still, so the numbers after that say little. A full-screen run on an unused PC is still to do.

**Arabic apps.** Both apps were run in Arabic and looked at: start page, settings, adding a PC, and on the phone also the help and a stream. Found and fixed: Windows settings on the wrong side and half empty, texts touching the edge of their boxes, a back arrow pointing the wrong way, and one help text starting on the wrong side. An Arabic keyboard types Arabic digits, which the apps refused in an address; they now accept them, tried on the phone only. The tray menu has a test, but was not looked at, because this Windows is in English. No native reader has checked the Arabic.

**The Arabic phone app also streamed** from the Linux test PC, through 1.5 Mbps: the notice was in Arabic, the picture was not mirrored, it shrank to 640 x 360, and was full again about 25 seconds after the connection returned.

After the changes: 164 Rust tests pass. With the screen on, the Windows engine passes all 1063 tests, also the 3 that failed until now. The pairing and apps test passes, and all patches rebuild the same source. **Not tried:** a real controller, a controller through a stream to Windows, a PlayStation 5 controller, and a real phone.

## Sudden drops and blocked ports, 26 December 2026, 15:30

**Sudden drops.** An app that loses a picture waits for a fresh one and says nothing about those in between. So about 2 of 6 lost pictures are reported even when nearly all are lost, and the engine even sends more for a moment, up to 24 Mbps, because of the fresh full pictures. Hesper lowered the bitrate in small steps, 0.3 s each. Now heavy loss halves it at once, and a second time if the loss goes on. From 40 to 5 Mbps, with real video from the Linux engine:

| | Before | After |
| --- | --- | --- |
| Excess dropped at once: missing in the first 3 s | 62 to 73% (5 runs) | 39 to 45% (4 runs) |
| The same, pictures a second in the 30 s after | 34 to 47 | 36 to 48 |
| Router that keeps 400 ms: missing in the first 3 s | 37 to 64% (4 runs) | 47% (1 run), so no clear gain |

Hesper also tests now and then whether more fits. On a very weak connection such a test loses a few pictures, and an earlier version of this change took that for a sudden drop, again and again. An existing test found it, and a new one guards it.

**Still weak:** about 4 of 10 pictures are missing in the first 3 seconds.

**Blocked ports.** On this PC, WSL with mirrored networking held ports 43255 to 47350, which `netstat` does not show. If that happens to a port of the engine, streams can't start and only the engine's log says so. Hesper's page and `hesper-host doctor` now name the port and say what to do. Tested with ports held by a test, not with the engine's own ports held by WSL.

## Installer, checked without installing, 26 December 2026

- The engine package was built by hand without a version and called itself `0.0.0-bbe4a50-dirty`, which is not a valid Windows Installer version. It is rebuilt as `0.1.0`, and packaging now refuses such an engine. With the new build all engine tests that can run here pass (1063, 15 skipped), and so does the pairing and apps test.
- Windows Installer ignores errors of the engine's setup script, so an engine without its service would have looked installed. `install.ps1` now checks that the engine runs, repairs it up to three times, and otherwise says what to do. Tested with a stand-in for the service.
- Read in the source, not tried: the package replaces a Sunshine with a higher version number, and nothing in it deletes settings or paired devices.

**Not tried:** installing the Host.

**The Windows app's installer** was run in a temporary folder with Arabic in its name: install, update, an update while the app is open or a file is in use, an unfinished earlier update, an incomplete package, and removal. The app opened from its shortcut. Windows' usual way to make shortcuts fails when the account name is in Arabic, so the installer uses another. **Not tried:** the real Start menu, Windows Settings, and another PC.

**Tried and dropped:** halving the pictures a second 0.1 s after a sudden drop, instead of after 1 s. In 3 streams 39 to 50% were missing in the first 3 seconds, so it does not help, and it made the picture too small on a very weak connection.

## Full screen from the Windows engine, 26 December 2026

The whole screen was a moving picture, encoded by the Intel chip in HEVC. One run of 90 seconds, on an engine without patch 0013:

| | Pictures a second | Missing |
| --- | --- | --- |
| Good connection, 40 Mbps | 54.1 | **11.5%** |
| First 3 s after the drop to 5 Mbps | 26.0 | 47.3% |
| After that | 28.6 | 4.2% |
| 40 Mbps again | 43.1 | 1.6% |

**Pictures were lost on a good connection.** The engine sent up to twice the chosen bitrate, and only about the chosen part arrived. Two causes were found in the source and the logs:

- **Bursts.** Sunshine sends each picture as if the line carried 800 Mbps, so a large one arrives all at once and is partly dropped.
- **Too many fresh pictures.** After a loss the app asks for a fresh, full picture many times a second. The engine sent one each time, up to 16 within 3 seconds, long before the first could have arrived.

Patch 0013 spreads out pictures that are too large for the bitrate, and sends one fresh picture at a time. With the Linux engine, 4 streams needed 5 to 8 fresh pictures after the drop instead of 8 to 16 (6 streams without this part). The share missing in the first 3 seconds hardly changed: 36 to 48%. In one stream with only the first part, no complete picture arrived for about 2.5 seconds; it is not known whether that can still happen. All engine tests pass.

**Not tried yet:** the Windows engine with patch 0013, full screen. That is where it should matter most, because its full pictures are larger.

## First real installation, 26 December 2026, 16:18

`install.ps1` (package of commit 6d6e3e2) ran on the Legion as administrator, over an original Sunshine 2026.914.233613. It took under a minute and needed no restart.

- The engine is version 0.1.0 and runs as a Windows service that starts by itself.
- The paired device is still listed. `apps.json` and `sunshine.conf` are unchanged.
- Hesper opens from the Start menu, its page answers on this PC only, and it is connected to the engine. The firewall rules are there.
- `doctor` finds both graphics chips, the screen and Tailscale, and nothing that stops a stream.

**Not tried yet:** starting after a restart, removing, and repairing.

**First stream to a real phone,** a Galaxy S23 Ultra with plain Moonlight, over the home Wi-Fi, 16:19 to 16:23. The phone did not have to pair again.

| | |
| --- | --- |
| Length | 3 min 22 s |
| Picture | 1080p, 60 pictures a second, HEVC from the Intel chip |
| Bitrate | 6.0 to 15.0 Mbps, 10.6 on average, changed 60 times. 15.0 was the most this phone's setting allowed |
| Delay | 13 ms on average |
| Pictures lost | 0.01% |

The tester said it worked well. These are Hesper's own figures; the phone was not filmed.

## Real mobile data with Hesper, 26 December 2026, 16:25

The same Galaxy S23 Ultra with plain Moonlight, Wi-Fi off, through a Tailscale relay ("mad"), to the Hesper installed on the Legion. Hesper's own live figures, read once a second.

| | Last night: Sunshine, fixed bitrate | Now: Hesper, the 84 s in which the phone answered |
| --- | --- | --- |
| Pictures lost while a video played | mostly 45 to 65% | 0.1% on average; seen in 2 of 84 seconds, 6% at most |
| Pictures a second | mostly 20 to 35 | 31 on average, steady at 30 from second 13 on, which Hesper chose |
| Sent | fixed 20 Mbps setting | 3.5 Mbps on average, target from 1.1 to 7.6 |
| Delay | 62 to 76 ms | 95 ms on average, up to 505 ms twice for a moment |

This is not an exact comparison: another moment, and we did not check that the same video played. Hesper counts what the phone reports; the phone was not filmed this time.

**The stream then ended badly.** About 85 seconds in, the phone stopped answering, and ten seconds later the engine closed the stream ("Ping Timeout"). It is not known yet whether the phone lost its connection or the app was left. **A fault of ours:** in those last seconds Hesper kept raising the bitrate, from 4.3 to 8.3 Mbps, because nothing reported a loss. Silence should make it careful instead. Fixed since, see below.

**Also seen:** it often stays at 30 pictures a second although short moments carried 6 to 8 Mbps. The reason is [below](#back-after-a-passing-jam-26-december-2026).

## A silent phone, 26 December 2026, 17:00

The fault above, made again on purpose: our engine on Linux, streaming to our Android app on an emulated phone, and the link cut for 6 seconds.

- During the cut the engine heard of no new loss, and the delay stayed at 15 ms. To the Host that looked perfect.
- With patch 0014 the engine also says how long the device has been silent: at most 104 ms in 8 normal seconds, then rising to 6,024 ms, and back below 100 ms as soon as the link returned.
- The Host now stops raising after half a second of silence, and halves the bitrate each second from the first second on, down to its lowest level. Afterwards it climbs again. This part is checked by tests with made-up samples, not in the same stream.

Rust: 171 tests pass. Windows engine: all 1,066 tests pass. Not repeated: the pairing test, because the installed Hesper uses its places. This change does not touch pairing. **Not installed on the Legion yet.**

## Finger control on the phone, 26 December 2026, 16:50

After the two phone streams with plain Moonlight, the tester said controlling the PC from the phone was very bad. Moonlight counts finger distances in pixels. On a sharp phone screen a tap that moves one millimetre becomes a movement, scrolling runs 3 to 5 wheel units for every pixel, dragging needs a long wait, and there is no zoom and no visible keyboard button.

Our app now has its own control ([what each gesture does](../../client/android/README.md#fingers)). Tested with our app on an emulated phone, 2340 x 1080, streaming from our engine on Linux. This is what the PC received:

| Gesture | The PC received |
| --- | --- |
| Tap | Left down, left up |
| Slide 400 pixels in 1.5 s / in 0.12 s | Pointer moved 169 / 497 |
| Hold, then slide | Left down, movement, left up |
| Tap with two fingers | Right down, right up |
| Two fingers up 300 pixels | 443 wheel units, 3.7 steps |
| Pinch | Nothing; the picture grew |
| Direct touch: tap in the middle | Pointer exactly in the middle, click |
| Direct touch: hold / hold and slide | Right-click / drag |
| Ctrl in the bar, then C twice | Ctrl was let go after the first C |
| Three fingers | The keyboard opened, and the place touched before stayed visible |

14 new tests cover the gestures. One found that touching the screen to stop a moving page also clicked; fixed. **Not tried yet:** a real phone, which is what counts here.

## Back after a passing jam, 26 December 2026

In the mobile data stream the picture stayed at 30 a second for most of the time. That was right for the bitrate, but the bitrate was too low: twice the delay jumped for about a second without any loss, Hesper cut twice (from 6.1 to 1.1 Mbps in one case), and then crept back for more than 20 seconds. The second cut of a jam was taken for a new, lower limit.

Now Hesper remembers the bitrate from before a jam that only delayed. Once the delay is normal again for 1.5 seconds it returns quickly to half of it, then climbs as usual. If the jam comes back meanwhile, it forgets this. Simulations only, old and new rules side by side:

| | Before | Now |
| --- | --- | --- |
| Average in the 10 s from a deep jam on, compared with just before it (3 cases) | 42 to 45% | 63 to 69% |
| The same over 54 jams of all shapes | 70% | 78% |
| 48 steady connections of 2.5 to 14 Mbps: share used | 73.9% | 74.2% |
| ... pictures lost | 0.28% | 0.26% |

**Not tried yet** on real mobile data.

## Changing networks, 26 December 2026, 17:17

Our Android app on an emulated phone, streaming from our engine on Linux, Wi-Fi switched off in the middle. The phone still had mobile data.

| | Before | With patch 0010 |
| --- | --- | --- |
| From Wi-Fi off to connected again over mobile data | 14 s, one run | 5.3 s, one run |

Before, the app waited for ten seconds of silence. Now Android tells it that the network is gone. In a second, longer run Wi-Fi came back: the stream stayed on mobile data for another 47 seconds, until Android closed that connection, and was connected over Wi-Fi 6 seconds later. A phone set to keep mobile data always on may stay on it. Not tested: a real phone, and a stream through Tailscale, which should move by itself.

The same run showed that two buttons of the control bar were cut off in Arabic. Fixed.

## Before anyone signs in, 26 December 2026, 17:45

After a restart the engine runs before sign-in, but the Hesper Host does not. Until now nothing adjusted the stream then. With patch 0015 the engine does it by itself, with simpler rules than the Host's: less after lost pictures, a growing delay or silence, then slowly more. It never changes the picture size.

Real video from our engine on Linux, no Host, connection cut from 40 Mbps for 35 seconds. One run each:

| | Cut to 5 Mbps | Cut to 1.5 Mbps |
| --- | --- | --- |
| First 3 seconds | 23 fps, 60% lost | 3 fps |
| The other 31 seconds | 41 fps, 10.5% lost | 27 fps, 19% lost |
| After it is good again | 56 fps, none lost | 39 fps, none lost |

The first version lost 58% at 1.5 Mbps, because it only noticed long delays; fixed. The old engine was not run in the same test, so this is not a before and after comparison.

**A Host that comes and goes:** a small stand-in for the Host connected during a stream and asked for 3.5 Mbps. The engine stopped deciding, used 3.5 Mbps, and went on from there two seconds after the Host left. If automatic quality is switched off in Hesper, that choice only counts while Hesper runs.

1,072 tests pass on Windows, 28 link tests on Linux. **Not tried:** the real sign-in screen, the installed service, and real mobile data.

## An installer to double-click, 26 December 2026, 18:30

The Hesper app for the PC you want to reach could only be installed by typing a command as administrator. Both Windows packages now have the same `Install Hesper.cmd`: a small window in English, French or Arabic, like Windows. For this app Windows asks for permission first.

`tests/installer/run.ps1` runs the window against a pretend installer: 7 endings in 3 languages, all 21 right. Nothing is installed. One fault was found by really starting it: after the permission question the window would have stayed invisible. Fixed.

**Not tried:** the real permission question with this window, and a real installation through it. No native reader has checked the Arabic.

## Our app on the first real phone, 26 December 2026, 18:27

The Hesper app on a Galaxy S23 Ultra, at home on Wi-Fi, with the Host installed at 16:18. Seen in a 44 second screen recording by the tester, who said nothing about how it felt.

**Works on the real phone:** pairing and streaming, 6 to 7.3 Mbps, 0% lost, 1 to 5 ms; tapping, scrolling, switching windows in the taskbar, both control modes.

| Seen in the recording | Now (patch 0011) |
| --- | --- |
| The open bar covered about a quarter of the screen, with window titles and tabs | One low row. The picture gets a little smaller and stays whole. Closed, the button sits beside the picture |
| With the keyboard open only a thin strip was visible, not where one types | The picture moves to the pointer. The strip is still low: phones have little height on their side |
| The last arrow key was cut off | All keys fit, in French |
| 1280 x 720, so desktop text was blurry | 1920 x 1080; the stored old value is changed once |

On the desktop the app now keeps the pointer itself instead of sending movements, so it knows where it is. When started for a game it still sends movements. If someone moves the mouse on the PC meanwhile, the pointer jumps back at the next touch.

Checked on an emulated phone by what the PC received: moving, clicking, typing, and following the pointer while zoomed. **Not tried yet** on the real phone, and not with a game.

## The phone could not connect over mobile data, 26 December 2026, 19:00

The Hesper app on the S23 was paired at home. On mobile data it did not connect. No stream request reached the engine, although the phone was online in Tailscale.

**Likely cause, from the code:** an app that finds the PC on the home network saves only the home address. The PC never said that it also has a Tailscale address. The earlier mobile test used Moonlight. The phone itself was not inspected.

**Fix (engine patch 0016):** the engine tells its Tailscale address to paired devices. Moonlight's own field for a second address carries it, so the app did not need a change.

| Checked with the Linux test PC and an emulated phone | Result |
| --- | --- |
| The engine finds the address by itself (a stand-in address) | The app learned it within 8 seconds |
| Someone who is not paired asks | Does not get it |
| Home route cut, only the second address left | The app connected and streamed |

The last row used an address set by hand, because the emulated phone cannot reach a Tailscale address of the test PC. All 1,073 engine tests pass on Windows. **The real phone then connected** over mobile data, see below. A phone must open Hesper once at home after the update to learn the address.

## Our app on real mobile data, 26 December 2026, 19:42

The Hesper app on the S23, Wi-Fi off, through a Tailscale relay. It connected, so patch 0016 works on the real phone. The tester called the stream bad. Hesper's figures show two faults of ours.

| Seen | Cause | Now |
| --- | --- | --- |
| At second 13, on a nearly still page, the target fell from 8.8 to 0.7 Mbps with nothing lost. The picture went to 720p, then 540p, for about 40 seconds | A late reply was taken as proof that the connection carries only what we happened to send. A replay with the real code gives 0.69 Mbps | A late reply on a still page only makes Hesper careful, never below 3 Mbps. If it stays late, it cuts as before |
| From 19:45:03 the connection got very weak, and the delay grew to almost 10 seconds | The lowest bitrate of 0.5 Mbps really sent 1.1 Mbps, because each picture costs whole packets. The step to 15 pictures a second never came with HEVC | At one second of delay: 5 pictures a second and 100 kbps until the queue is empty. The 15 step now also comes when the pictures themselves cost too much |

About 48 MB were sent in about 3 minutes. The phone was not filmed, and why the last short stream ended is not known.

**The second fault made again**, engine and Host against our test client, 0.8 Mbps with up to 10 seconds of queue, one run each:

| | Before | Now |
| --- | --- | --- |
| Delay while weak | 2.6 to 4.2 seconds, to the end | Back under 0.2 seconds after 13 seconds, then 0.06 to 0.5 |

Pictures lost in the first queue stay lost: about a third while weak, before almost half. The usual test at 5 Mbps is practically unchanged: 4.1, 4.1 and 4.2% missing before, 4.5, 4.8 and 6.6% now.

A Host built with `HESPER_TEST_PLACE=1` has its own ports and pipe, so this test runs next to an installed Hesper. The real phone tried both, see below.

## The second real stream on mobile data, 26 December 2026, 20:21

The same phone and relay, 128 seconds, about 19 MB, with both fixes above. The user: "Better, not good yet". The delay never grew past 0.6 seconds, but the picture stayed at 540p and 15 pictures a second for most of the time, with a target near 0.5 Mbps.

**Cause.** Replies on this route jump between 0.19 and 0.58 seconds, and one early reply took 69 ms. Hesper took that for a full connection. The engine also measures only about every 500 ms and repeats the number in between, and Hesper counted a repeat after 400 ms as a second late reply.

**Now.** A full connection makes every reply late; a jumpy one still has quick replies in between. If one reply in four comes more than 20 ms earlier than the one before, Hesper judges by the quickest of the last three, and a repeat counts only after 800 ms. That mark fits 85% of this stream.

| Controller alone, simulated full connection, share of it used | Before | Now |
| --- | --- | --- |
| Steady replies, 1, 2 and 6 Mbps | 97% | 97% |
| Jumpy replies, 1 Mbps | 50% | 68 to 75% |
| Jumpy replies, 6 Mbps | 8% | 64 to 74% |

| Real engine and Host, test client, jumpy replies (`run.py --jumpy --slow 3000 --queue 1000`), one run each | Before | Now |
| --- | --- | --- |
| 40 Mbps, second 20 | 1080p, 30 pictures, 3.5 Mbps | 1080p, 60 pictures, 15 Mbps |
| 40 Mbps again, 30 seconds after the weak part | 540p, 15 pictures, 0.5 Mbps | 1080p, 60 pictures, 15 Mbps |

While the connection was weak, the new rules tried more: 18% of pictures were missing, before none.

**Steady connections are untouched.** Twelve recorded streams, with and without their loss reports, give exactly the same decisions with the old and the new rules.

**Still open**
* Sometimes the picture froze for about 4 seconds when a steady connection suddenly got much slower: 2 of 11 runs with the new rules, none of 14 with the old ones, but the replays above show no difference in the rules. Nothing arrives whole then, so nobody reports a loss, and Hesper braked too gently. If the delay does not fall after a first cut, the second one now goes to 40%, once, and only on steady routes. In a simulation the target fits again after 1.6 seconds. Three usual streams, a very weak and a jumpy one ran as before, but the freeze did not come up in them, so this is not proven in a real stream. A route that only gets longer now drops to about a quarter for a moment and is back after 9 seconds.
* On the phone Hesper often sent more than its target: about 1.3 times at 1080p, almost 2 times at 540p. Partly explained: our live target goes to the encoder whole, and repair data comes on top (20%, at least 2 packets a picture) with padding. By calculation that gives about 1.3 times at 1.4 Mbps, not 2. The RTX encoder, tried alone through ffmpeg with one-picture buffers at 540p and 720p, stays between 0.86 and 1.14 times what it is told, so it does not explain the rest; the engine's own live changes were not part of that try. The next recording should count picture data and repair data apart.
* The new rules on the real phone.

## The new look, the widget and controllers, 26 December 2026, 21:45

One design for the Android app, the Windows app, Hesper's page and the installer: [the direction](../design/direction.html).

**Android, on an emulated phone (Android 15), with our Linux engine as the PC.** Real streams, about 57 pictures a second. Nothing was tried on the real phone.

| Checked | Result |
| --- | --- |
| Adding a PC, pairing, app list, stream, a PC that vanishes, continuing | Works |
| Light and dark, English, French and Arabic, phone and tablet size, controller only | Looked at, not every combination |
| Connection panel in the stream | Shows delay, data, pictures and losses as measured by the phone |
| Widget | Named the right PC and the time. One tap opened its desktop |
| A pretend Xbox Series controller through a real stream | Every button with Share and the Xbox button, arrows, half-pulled triggers and both sticks arrived in Linux. Unplugged and plugged in again during the stream: works. View + Menu + LB + RB leaves |
| `tests/stream/run.py --pad`, the test client with a connection cut from 40 to 5 Mbps, one run | 30 rounds: no wrong button, no wrong axis, and the rumble reached the client |
| Link cut for 13 seconds during a stream | "Connection lost" appears. The picture was back within 9 seconds of the link returning |
| Buttons drawn on the screen | A stick and the arrows arrived in Linux |
| Tests | All 40 pass, 11 of them new. The release version builds and starts |
| All 12 patches on a clean copy | Give exactly the tested source |

The very first press after connecting makes the controller appear on the PC, so a game can miss that one press.

**Found on the way:** cards on the home screen could change places just as a finger came down, and the tap hit another PC. Taps are now ignored for 0.7 seconds after that.

**Windows app.** Built from a fresh copy with all 8 patches. Looked at in the real program, dark: the first page, adding a PC, settings, licences, and changing to Arabic while it runs. Everything else was looked at with made-up PCs and apps in the same pages: 480x420 to 4K, light and dark, three languages, not every combination. **No PC was paired and no stream was opened with it.**

**Hesper's page.** All 17 pictures pass. A real Host serves it too, with a warning about the missing engine, as it had none.

**The installer window:** all 21 cases pass, with a pretend installation.

**Not tried:** a real controller, rumble in a hand, a controller on a cable, battery level, and a stream with the new app to Windows. [The steps for a real controller](CONTROLLER.md).

## One installer file for each Windows package, 26 December 2026, 22:20

- **Screens:** 184 checks of all states, in three languages, light and dark. Nothing overlaps or is cut off.
- **The real Windows app** was installed from its single file into a throwaway folder with an Arabic name, updated, and removed: 3 to 5 seconds, nothing left behind.
- **The whole program** ran on an invisible desktop with a pretend package: open, Enter, progress, done, Esc. It does not close halfway.
- **The PC package:** its working half reported every step through the pipe, with a pretend `install.ps1` and without administrator rights.

**Not tried:** a real installation on the PC with `Install Hesper.exe`, with Windows' question and the engine.

## Sending no more than the target, 26 and 27 December 2026

On the phone Hesper sent 1.3 to 2 times its target. **Found:** Sunshine keeps 20% free for repair data when a stream starts, but our live changes gave the encoder the whole target, and repair data came on top. The highest bitrate was not affected, so home streams stayed within the limit set in the app. Very small pictures also cost more than 20%: each one travels in whole packets, with at least 2 repair packets.

**Changed** (engine patch 0018): the target now includes repair data. The highest bitrate still gives the encoder exactly what it had. The engine also reports picture data apart, for the next recording.

Real streams from our engine on the Linux test PC, H.264 made by the processor, seconds 35 to 59 of the weak part. Old and new rules of the Host are the same; only the engine differs.

| Weak part | Sent, as a share of the target: before | Now | Longest delay before | Now |
| --- | --- | --- | --- | --- |
| 1.5 Mbps, 2 runs each | 1.20, 1.18 | 0.97, 1.00 | 116, 174 ms | 167, 169 ms |
| 0.8 Mbps with a 10 s queue, 2 runs each | 1.31, 1.32 | 1.07, 1.00 | 2,954, 2,956 ms | 338, 372 ms |
| 1.5 Mbps, jumpy, 2 runs each | 1.18, 1.07 | 0.72, 1.11 | 438, 371 ms | 433, 425 ms |

**Care with these numbers:** another program (Blender) used the whole processor during part of the runs, which lowered the frame rate of both versions. Pictures a second can't be compared there. In the one pair without it (1.5 Mbps, seconds 30 to 60) the new version showed 26.1 pictures a second instead of 20.0 and 704 instead of 633 kbps arrived. One pair proves little. On the 40 Mbps part both sent about 14.7 Mbps.

1,074 engine tests pass on Windows and 30 link tests on Linux.

Installed on the Legion on 27 December at 16:51. The almost 2 times seen at 540p should become smaller, not disappear, because of the small packets.

## A game that did not open, 27 December 2026, 14:36

Starting a game from the phone failed. The engine's log shows two tries, both refused by Windows with error 740: the program needs administrator rights. Nothing in the program itself asks for them, but it was marked "Run as administrator" in that Windows account. Many people set games that way.

**Fixed** (engine patch 0019): after error 740 the engine tries once more with normal rights. It does not use administrator rights, because then any program running on the PC could add itself to Hesper's list and get them without Windows asking.

**Tested:** a copy of a small Windows program with the same mark starts, and Windows accepts two real games this way. For those the process was made frozen and closed at once, so the games themselves did not run in this test. A program that cannot work without administrator rights will open and may then fail.

**Still open:** when an app does not start, the phone only shows a general error, and Hesper's page says nothing.

## The game opens, and a bad mobile stream, 27 December 2026, 16:51 to 17:05

The Legion got the new design, and engine patches 0018 and 0019. The game then opened from the phone: the engine's log shows it starting with normal rights, twice. One of those runs ended with code -1073741819. Whether the game crashed is unknown.

**The stream over mobile data was bad.** Everything went through a Tailscale relay in another country. Measured for about 50 seconds:

| Measure | Result |
| --- | --- |
| Delay to the phone, median | 108 ms |
| Pings without an answer | 13 of 50 |
| Data sent | Mostly 1 to 3 Mbps |
| Changes of picture size, whole stream | 13 |

The PC was not the limit: about 10% processor and 40% graphics card. This can't separate the relay's limit from the mobile connection's. **Weak mobile connections are Hesper's biggest open problem.** A steadier choice of picture size is being tested and is not in this version.
