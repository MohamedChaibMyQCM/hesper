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
- The engine can't use the RTX yet while the Intel chip draws the screen.

## NVIDIA RTX 5070 Laptop

Same pictures and steps, through the engine's own NVIDIA code (`HesperNvencTest`). Each step lasts 2 seconds, with the first half second left out. No screen is needed.

| Asked | H.264 text | H.264 noise | HEVC text | HEVC noise | AV1 text | AV1 noise |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 15,000 | 7,555 | 14,609 | 5,210 | 14,577 | 2,383 | 19,353 |
| 5,000 | 3,427 | 5,006 | 3,629 | 6,605 | 1,936 | 24,811 |
| 1,500 | 1,123 | 3,297 | 1,672 | 1,813 | 1,382 | 20,437 |
| 3,000 | 2,484 | 3,460 | 2,230 | 3,217 | 1,585 | 22,026 |
| 1,000 | 813 | 3,470 | 1,183 | 1,904 | 1,017 | 24,596 |
| 8,000 | 5,601 | 7,894 | 4,174 | 9,170 | 2,109 | 22,702 |
| 20,000 | 5,162 | 19,305 | 4,119 | 19,293 | 1,947 | 21,537 |

- **The change works for all three codecs.** It normally takes under 0.3 ms and adds no key frame. In these runs no frame took longer than 4 ms.
- **AV1 can't go below about 20 Mbps on the noise picture.** An encoder freshly opened at 3 Mbps does the same, so the live change is not the cause. We have not checked how AV1 behaves in real games.
- HEVC goes up to about a third over the target on noise at 5 Mbps, also when freshly opened.
