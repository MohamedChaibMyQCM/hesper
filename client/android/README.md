# Hesper for Android

The app is [Moonlight for Android](https://github.com/moonlight-stream/moonlight-android) 12.2 (GPL-3.0) at the exact version in `MOONLIGHT_COMMIT`, with the patches in `patches/` applied in order.

| Patch | What it does |
| --- | --- |
| 0001 | Builds it as Hesper, with its own app id, `com.eosia.hesper`, so it installs next to Moonlight |
| 0002 | Contacts only your PC. Moonlight also asks its own servers for your public address and for blocked ports |
| 0003 | Hesper home screen, icons and wording in English and French |
| 0004 | Reopens a broken stream by itself |
| 0005 | Sends this device's name when pairing, so Hesper's page can show it |
| 0006 | Follows a change of picture size while streaming, if the phone's decoders can |
| 0007 | Shares copied text with the PC while streaming. A switch in the settings turns it off |
| 0008 | Speaks Arabic, from right to left. Accepts an address typed with Arabic digits |
| 0009 | New finger control, zoom and a control bar |
| 0010 | Reopens the stream at once when the phone leaves the network it runs on |
| 0011 | A control bar that covers nothing, a picture that follows the pointer, and 1080p instead of 720p |
| 0012 | The new look on every screen, a connection panel in the stream, a home-screen widget, controller support with a test screen, and our own names everywhere outside the Licences page |

`prepare.sh` also applies `client/common/clipboard.patch` to Moonlight's shared library.

## Fingers

The small button at the top of the stream opens the control bar: keyboard, Esc, Tab, Ctrl, Alt, Shift, Win, Del, arrows, and a switch between two ways to point. Ctrl, Alt and Shift stay on for the next key or click.

| | Trackpad (at first) | Direct touch |
| --- | --- | --- |
| Tap | Click where the pointer is | Click right there |
| Slide | Move the pointer: slow is exact, fast goes far | Scroll |
| Hold | Press, then slide to drag | Right-click, or slide to drag |
| Tap, then slide at once | Drag | Scroll |

In both: two fingers scroll, or right-click with a tap; pinch to zoom, and two fingers then move the picture; a tap with three fingers opens the keyboard. The picture moves up so that the place you touched stays above the keyboard. Zoom needs Android 7.

## The look

"Two sides, one light": see `docs/design/direction.html`. The H of the logo grows wide and joins this device and the PC. Dim: the PC is off. A star between both: ready. Arms reaching: connecting. An orange line: connected, and thicker is better. Colour belongs only to that. Light or dark follows the phone; the stream is always dark.

`fonts.py` builds the letters in patch 0012: Hanken Grotesk and IBM Plex Sans Arabic in one font. It needs `fonttools` and `brotli`.

**Connection** in the control bar shows the network delay, the data used now, pictures per second and what got lost, all measured by the phone itself.

**The widget** is placed from a PC's menu with "Put it on the home screen", or from the phone's own widget list. It says whether the PC answered, and when. One tap opens the desktop. Android lets it look by itself only every 30 minutes, so it also looks when Hesper closes and when its arrow is tapped.

## Controllers

The whole app works with a controller alone. In a stream, View + Menu + LB + RB leaves. The controller button on the home screen shows live what a controller sends.

| Xbox Series X\|S controller | Bluetooth | Cable |
| --- | --- | --- |
| Buttons, sticks, triggers, Xbox button, Share | Yes | Yes |
| Rumble | Yes, if Android offers it | Yes. Where Android cannot, Hesper reads the controller itself and asks once |
| Rumble in the triggers | No, Android does not pass it on | Only with "Always use it", and only if the PC sends it. Our Windows engine does not yet |
| Battery | From Android 13 or 14 on, by phone | Four rough steps, to the PC only |

None of this was tried with a real controller yet: [the steps](../../docs/test/CONTROLLER.md).

Games on a Windows PC see an Xbox 360 controller, which has no Share button: the engine turns Share into the Xbox button.

## When the connection breaks

- **Up to about 10 seconds:** the stream stays open and continues.
- **When the phone leaves the Wi-Fi the stream runs on:** it reopens at once over the next network. With Tailscale on, the stream runs on Tailscale's own connection, which moves by itself.
- **Longer:** the app looks for the PC for two minutes and reopens the stream. It tries every address it knows, so it can move from the home address to the Tailscale one.
- **It does not retry** when you or the PC ended the stream on purpose, when the stream never worked, or for an error that would come back.

## Build

You need Git, Java 17 or newer, and an Android SDK with NDK 27.1.12297006.

```sh
bash client/android/prepare.sh build/android
bash client/android/build.sh build/android            # test version, "Hesper (test)"
bash client/android/build.sh build/android release    # unsigned release
```

`icons.py` redraws the icons in patch 0003.

## Limits

- Android only lets the app in front read the clipboard, and shows a short message when Hesper does. Text that is older than 10 minutes when the stream starts is not sent.
- The app speaks English, French and Arabic. The other languages of Moonlight are left out: they would mix its sentences with ours. An AI wrote the Arabic; a native reader should check it.
- Pairing from Hesper's page needs the Hesper engine on the PC. With plain Sunshine, use Sunshine's own page.
- There is no signed release yet.
