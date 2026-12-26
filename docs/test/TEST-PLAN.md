# Test: Sunshine, Moonlight and Tailscale

Goal: see how good the existing tools are before choosing open or closed. About one hour of your time. **Nothing is installed yet.**

## What I found on the Legion (26 December 2026)

| Check | Result | Meaning |
| --- | --- | --- |
| Graphics | RTX 5070 Laptop, driver 621.47. H.264, HEVC and AV1 encoding all worked in a 3-second trial at 1080p | The hardware is ready |
| Screen | 2560 × 1600 at 239 Hz, **driven by the Intel chip** | Sunshine captures from the chip that drives the screen. Check that the RTX still encodes |
| Controllers | ViGEmBus 1.22.0 already installed | Xbox 360 and DualShock 4 emulation should work |
| Network | Wi-Fi, set to **Public** | Windows Firewall is stricter. A cable would give fairer results |
| Sleep | Never sleeps by timer, and closing the lid does nothing | Good. Still keep the lid open: closing it may turn off the screen that Sunshine captures |
| Ports | Nothing uses Sunshine's ports | No conflict found |
| Not installed | Sunshine, Moonlight, Tailscale | |

## What to install

| Where | File | Source | Size |
| --- | --- | --- | --- |
| Legion | `Sunshine-Windows-AMD64-installer.msi`, v2026.914.233613 | [GitHub release](https://github.com/SunshineStream/Sunshine/releases/tag/v2026.914.233613) | 33.7 MB |
| Legion | `tailscale-setup-1.106.6-amd64.msi` | [pkgs.tailscale.com](https://pkgs.tailscale.com/stable/) | 171.6 MB |
| Second device | Moonlight and Tailscale | Its app store, or [moonlight-stream.org](https://moonlight-stream.org) and [tailscale.com](https://tailscale.com/download) | |

Expected SHA-256, to check before opening:

- Sunshine: `1d7fed8beecd5889dc7ff14cf9f42d6d38f37c3066c13c6c2a5f4e91847e0ccf`
- Tailscale: `9b7bef47bc3b6eb717118fc591413321eb0737c59b801c5347ec71dd25cab38b`

A phone is a good second device: turn Wi-Fi off and it is on a different internet network.

## Set up

Steps marked **You** need your password, account or approval.

1. Install both files on the Legion. **You** approve the Windows prompts.
2. **You** sign in to Tailscale on the Legion and on the second device, with the same account.
3. **You** open `https://localhost:47990` on the Legion and create the Sunshine user name and password. The browser warns about the certificate because Sunshine makes its own; that is expected on this address only.
4. In Sunshine, leave **UPnP off** and set **Origin Web UI Allowed** to **localhost only**. Do not open any port on your router.
5. In Moonlight, add the Legion by its Tailscale address. **You** type Moonlight's PIN into Sunshine.
6. In Moonlight, turn on the performance statistics overlay.

## Tests

Before each test, start the recorder on the Legion with that test's name. Example:

```powershell
powershell -ExecutionPolicy Bypass -File .\record.ps1 -Name home-1080p -Seconds 300
```

| # | Name | Do this for 5 minutes | Settings |
| --- | --- | --- | --- |
| 1 | `home-1080p` | Same Wi-Fi: move windows, type, scroll, play a video with sound | 1080p, 60 fps, 20 Mbps |
| 2 | `home-game` | Same Wi-Fi: play a single-player game with a controller | 1080p, 60 fps, 20 Mbps |
| 3 | `away-1080p` | **Different network** (phone on mobile data): repeat test 1. Uses about 750 MB | 1080p, 60 fps, 20 Mbps |
| 4 | `away-drop` | Different network: turn the connection off for 20 seconds, then on. Is the game still open? | Same |
| 5 | `lock-screen` | Same Wi-Fi: lock the Legion with Win + L. Can you see and use the sign-in screen? | Same |

Do test 5 while you are beside the laptop. Avoid online games with anti-cheat.

## Write down

Fill this in from Moonlight's overlay and your own feeling. The recorder saves the rest.

| Test | Network delay (ms) | Decode time (ms) | Dropped frames (%) | Feel, 1 to 5 | Notes |
| --- | --- | --- | --- | --- | --- |
| 1 | | | | | |
| 2 | | | | | |
| 3 | | | | | |
| 4 | | | | | |
| 5 | | | | | |

## How the result helps the choice

These limits are my suggestions, to be changed if you disagree.

- **Points to open:** tests 1 to 3 feel 4 or 5, frames dropped stay under 1%, and your main complaints are about setup and design. Hesper would fix exactly those.
- **Points to closed:** the picture or delay itself is not good enough, and the cause is in Sunshine or Moonlight.
- **Fix, then repeat:** the recorder says "The RTX did not encode", or the path says "relay". Those are settings or network causes, not a verdict on the tools.

## One new fact for the choice

Sunshine's own documentation says full controller support on Windows (DualSense, Xbox Series, motion) now needs the **Virtual HID Broker, a separate paid licence for each machine**. The free ViGEmBus still covers Xbox 360 and DualShock 4, but it has reached end of life. An open Hesper would need an answer for this too.

## Undo

Uninstall Sunshine and Tailscale in Windows Settings, then Apps. Remove the Legion from your Tailscale account page. ViGEmBus was there before the test: leave it.
