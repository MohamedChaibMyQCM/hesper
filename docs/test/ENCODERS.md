# Can an encoder change its bitrate while streaming?

26 December 2026, on the Lenovo Legion (Intel UHD of the i9-14900HX), 1920 x 1080 at 60 fps, with the engine's own FFmpeg and Sunshine's encoder settings. Tool: [`engine/tests/bitrate_change.c`](../../engine/tests/bitrate_change.c). Each step lasts 3 seconds.

**Yes. Intel Quick Sync changes from the next frame, without a key frame or a pause.** Closing and reopening the encoder instead stops the picture for 260 to 740 ms and sends a key frame.

## Kilobits per second really produced

First half second of each step left out. "Text" is a scrolling page. "Noise" changes everywhere, the hardest picture possible.

| Asked | H.264 text | H.264 noise | HEVC text | HEVC noise | HEVC noise, low-delay off |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 15,000 | 10,012 | 15,179 | 1,585 | 13,049 | 14,283 |
| 5,000 | 4,264 | 8,090 | 2,411 | 7,005 | 3,660 |
| 1,500 | 1,542 | 8,067 | 1,708 | **650,670** | 1,351 |
| 3,000 | 3,182 | 8,072 | 2,204 | **545,692** | 3,096 |
| 1,000 | 1,006 | 12,127 | 1,304 | **536,403** | 747 |
| 8,000 | 7,889 | 8,049 | 1,823 | 13,353 | 7,970 |
| 20,000 | 7,500 | 21,423 | 1,526 | 18,871 | 19,829 |

## What we changed

**HEVC runs away at low bitrates** with Intel's low-delay rate control, which Sunshine switches on. It is not caused by changing the bitrate: an encoder opened at 1.5 Mbps fails too. Patch 0002 switches that option off for HEVC. H.264 keeps it, because it is more accurate there.

## Limits that remain

- H.264 can't go below about 8 Mbps on the noise picture at 1080p60. Only a smaller picture helps, which is why the plan also includes changing resolution. HEVC does not have this limit.
- With low-delay off, HEVC sends one large frame when the bitrate changes on a very busy picture: about 160 KB at 1.5 Mbps. On text it stays under 65 KB.
- AV1 is not available on this Intel chip.
- NVIDIA encoding has not been tested here: the engine can't use the RTX while the Intel chip draws the screen.
