# 0003. The codec is chosen when a stream starts, and stays

Date: 26 December 2026. Status: accepted while the user was away; they can still change it.

**Context.** Requirement FR-008 asks Hesper to adapt the codec to the network and the Client. The codec is agreed when a stream starts. Changing it later means a new agreement, a new encoder and a new decoder, with a pause in the picture.

**Decision.** Our apps choose the best codec both sides support when the stream starts: HEVC, or H.264 when there is no HEVC. Hesper does not change it during the stream. AV1 stays a choice in the apps' settings, not the first choice. On a slow connection Hesper changes bitrate, frame rate and picture size, and says so when H.264 is in use.

**Why.** We measured the RTX 5070's own encoder at 1080p and low delay. Picture quality is VMAF, 0 to 100, higher is better; the bitrate really used is in brackets.

| Clip and target | H.264 | HEVC | AV1 |
| --- | --- | --- | --- |
| Moving film, 1.5 Mbps | 69.4 (1.6) | 76.7 (1.4) | 76.2 (1.2) |
| Moving film, 3 Mbps | 80.9 (3.1) | 85.7 (2.6) | 86.2 (2.4) |
| Moving film, 6 Mbps | 89.3 (6.1) | 91.8 (5.0) | 92.5 (5.0) |
| Scrolling text, 1.5 Mbps | 96.6 (1.5) | 96.8 (0.5) | 97.5 (0.5) |

- HEVC is clearly better than H.264 at every speed, so there is no network on which changing down to H.264 helps.
- AV1 is about equal to HEVC here, so changing up to it is not worth a pause.
- The Intel chip, which encodes while the laptop's own screen is used, has no AV1.

**Limits.** Two clips of 20 seconds, one run, made with FFmpeg and not with our engine. Four of the six Intel HEVC runs failed in FFmpeg, so Intel is not compared. Other graphics chips can give other results.

**Look again when** a graphics chip without HEVC but with AV1 matters, or AV1 is measured clearly better.
