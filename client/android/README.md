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
- English, French and Arabic are complete. Other languages still have Moonlight's translations, with English for the sentences we changed. An AI wrote the Arabic; a native reader should check it.
- Pairing from Hesper's page needs the Hesper engine on the PC. With plain Sunshine, use Sunshine's own page.
- There is no signed release yet.
