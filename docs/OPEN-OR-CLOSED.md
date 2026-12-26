# Hesper: open source or closed?

Comparison for decision D-4, 26 December 2026. **Decided the same day: open source** ([decision 0001](adr/0001-open-source-on-sunshine-and-moonlight.md)). This is not legal advice.

**The choice in one line.** Open: start from Sunshine (Host) and Moonlight (Client), which already stream, and share our code. Closed: write the streaming ourselves, and keep our code private.

| | Open: build on Sunshine and Moonlight | Closed: write our own |
| --- | --- | --- |
| **Already there** | Desktop capture, NVENC, AMD and Intel encoding, decoding, audio, gamepads, pairing, HDR | Windows, NVIDIA and FFmpeg building blocks only |
| **Left to build** | The Hesper interface, one installer, Tailscale setup, connection signal, diagnostics, automatic quality | All of that, plus the whole streaming engine |
| **Existing code we would start from** | About 6 MB of C and C++, mostly C++, in active development since 2014, 2018 and 2021 | None |
| **Time to a first real session** | Short: the engine works before we start | Long: the engine is the hardest part of the project |
| **Clients** | Windows, macOS, Linux, Android and iOS exist | Windows first; each other system is new work |
| **Language** | C++ and Qt, so the Rust plan changes | Rust and Qt, as in the specification |
| **Main technical risk** | Following two large projects we don't control | Delay, input lag, sound sync and driver problems we must solve alone |
| **Main business risk** | Anyone may copy, change and resell our version | Running out of time or money before it works well |
| **What protects us** | Name, logo, service, support and speed | The code itself, plus the same things |

**New since the tests, 26 December 2026.** Real-time bitrate is now a core requirement. In our mobile data test Sunshine and Moonlight kept a fixed bitrate and lost about half the frames. Open would mean adding a controller to Sunshine, and perhaps to Moonlight; closed would mean building it with the rest of the engine. The middle way below fits worse now, because unmodified programs can't give us this control. 

Two outside developers have already written this for Sunshine, and neither version is in the official program:

- [Proposal 6181](https://github.com/SunshineStream/Sunshine/pull/6181), open since November 2026, about 2,200 added lines. It watches only delay, and by default waits for more than 100 ms during 2 seconds. Delay in our test stayed under 80 ms, so with those defaults it would probably not have reacted.
- [Proposal 5460](https://github.com/SunshineStream/Sunshine/pull/5460), closed in December 2026 after going quiet, about 3,800 added lines. It watches frame loss too, but works only with NVIDIA's encoder, which Sunshine does not use on the Legion today.

So it can be added to Sunshine, and open gives us a head start. It also shows we can't count on the project accepting our changes: we may have to maintain our own version. I read the descriptions and did not run either one.

## Licence duties

**Open (GPL-3.0)**
- Give everyone who receives Hesper the matching source code, under GPL-3.0.
- Keep the original copyright and licence notices, and mark our changes.
- We may charge money, but we can't stop buyers from sharing it.
- The name and logo can stay ours. The code licence doesn't give them away.
- Going closed later would mean removing that code, or getting permission from every copyright holder.

**Closed**
- Don't copy or adapt Sunshine or Moonlight code, including Moonlight's shared streaming library, which is also GPL-3.0.
- Use FFmpeg in its LGPL form: no GPL or "nonfree" parts, linked dynamically, with its source offered.
- Read NVIDIA's Video Codec SDK agreement before shipping. It sets conditions on redistribution.

**Both**
- Check patent licensing for H.264 and HEVC before selling. I did not confirm those terms.
- NVIDIA's agreement also restricts mixing its SDK with open-source licences, so check how Sunshine handles this before we change that part.

## A middle way

Hesper could be a separate closed app that installs and controls unmodified Sunshine and Moonlight. GPL-3.0 allows separate programs to be shipped side by side. Whether our app is truly separate depends on how closely they work together, so **a lawyer must confirm it**. We would also have less control over the experience, because the video window would still be Moonlight's.

## What should decide it

| Choose open if… | Choose closed if… |
| --- | --- |
| you want to use it soon, or prove people want it | you plan to sell the software itself |
| income would come from support, service or other EOSIA products | investors or partners need private code |
| the team is small | you can fund a long engine project |

**A step that commits you to nothing.** Install Sunshine and Moonlight on the Legion and a second device, connect them through Tailscale, and measure. You don't distribute anything, so no sharing duty starts. It shows how good "already there" really is, and gives a closed version a target to beat.

## Sources and limits

[Sunshine](https://github.com/LizardByte/Sunshine) · [Moonlight PC](https://github.com/moonlight-stream/moonlight-qt) · [Moonlight streaming library](https://github.com/moonlight-stream/moonlight-common-c) · [GPL-3.0 text](https://github.com/moonlight-stream/moonlight-common-c/blob/master/LICENSE.txt) · [FFmpeg legal page](https://www.ffmpeg.org/legal.html) · [NVIDIA agreement](https://developer.nvidia.com/nvidia-video-codec-sdk-license-agreement)

Features come from the projects' own pages; I have not run them. Code size comes from GitHub on 26 December 2026, and size is only a rough sign of effort. "Short" and "long" are judgements, not schedules.
