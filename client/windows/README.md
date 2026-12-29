# Hesper for Windows

The app is [Moonlight for PC](https://github.com/moonlight-stream/moonlight-qt) 6.2.0 (GPL-3.0) at the exact version in `MOONLIGHT_COMMIT`. `rename.sh` puts our name in its sentences and translations, then the patches in `patches/` are applied in order.

| Patch | What it does |
| --- | --- |
| 0001 | Builds it as `HesperClient.exe`, with its own name, version, icon and settings, so it lives next to Moonlight |
| 0002 | Contacts only your PCs. Moonlight also asks outside servers for updates, controller lists, your public address and blocked ports, and talks to Discord |
| 0003 | Hesper colours and wording, and sends this computer's name when pairing, so Hesper's page can show it |
| 0004 | Reopens a broken stream by itself |
| 0005 | Follows a change of picture size while streaming |
| 0006 | Shares copied text with the PC while streaming. A switch in the settings turns it off |
| 0007 | Speaks Arabic, with the pages mirrored. Accepts an address typed with Arabic digits |
| 0008 | The look it shares with the Android app and Hesper's page ([direction](../../docs/design/direction.html)), light and dark. Works with a controller or the keyboard alone. Other programs are named only under Settings, Licences |

`prepare.sh` also applies `client/common/clipboard.patch` to Moonlight's shared library.

This app is for the computer you hold. The PC you connect to runs the Hesper Host.

## When the connection breaks

- **Up to about 10 seconds:** the stream stays open and continues.
- **Longer:** the app looks for the PC for two minutes, at every address it knows, and reopens the stream. Esc stops it.
- **It does not retry** when you or the PC ended the stream on purpose, when the stream lasted less than 10 seconds, or for an error that would come back.

## Build

You need Git with Bash, Python with `py7zr`, and Visual Studio Build Tools 2022 with C++. [jom](https://wiki.qt.io/Jom) is optional and makes it faster.

```powershell
bash client/windows/prepare.sh build/pc
python client/windows/fetch-qt.py build/qt
client\windows\build.bat build\pc build\qt
```

The app is then in `build\pc\out\app`. `client\windows\package.ps1 -App build\pc\out\app` makes `Install Hesper app.exe`, and a zip with the same parts, the licences and the source.

## Install

Double-click `Install Hesper app.exe`. Or unpack the zip and double-click `Install Hesper.cmd`. Both install for your own account, without administrator rights, and add "Hesper Client" to the Start menu. A newer version installs over the old one. Remove it in Windows Settings, Apps; your PCs and settings stay. The app also runs straight from the unpacked folder.

## Limits

- English, French and Arabic are complete. Other languages show English for the sentences we changed. An AI wrote the Arabic; a native reader should check it.
- There is no signature, so Windows warns when you open the app from the internet. The installer speaks English, French and Arabic; details of a rare error stay in English.
- The app does not update itself. Install the newer version over it.
- Many of the older messages during a stream are still technical.
