# Architecture

```mermaid
flowchart LR
  subgraph PC["Your PC"]
    Page["Hesper page<br>127.0.0.1 only"] --- Host
    Host["Hesper Host<br>decides and explains"] <-->|"figures, bitrate, pairing, copied text"| Engine["Engine<br>patched Sunshine"]
    Host -->|asks| TS1["Tailscale"]
  end
  Engine <-->|"video, sound, control, copied text"| Client["Hesper for Android or Windows<br>or Moonlight"]
```

**The engine measures and obeys. The Host decides and explains.** If the Host stops, the stream goes on at its last bitrate. If the engine is plain Sunshine, streaming works, but quality doesn't adapt.

## Parts

| Part | What it does | Touches the system? |
| --- | --- | --- |
| `hesper-quality` | Chooses the bitrate from delay and lost frames, and the frame rate and picture size from the bitrate | No |
| `hesper-session` | The states of a session, and which steps are allowed | No |
| `hesper-telemetry` | Live figures, session summary, advice in plain words | No |
| `hesper-engine` | Messages to and from the engine | Opens the local pipe |
| `hesper-network` | Finds the path: home, direct or relay | Runs `tailscale status` |
| `hesper-update` | Signed updates: check, install, put the version before back | Only the updater's folder, with administrator rights |
| `hesper-files` | Shared folder: who may use it, safe names, receiving in pieces | Only its one folder |
| `hesper-device` | Graphics, screens, power, services, clipboard, virtual screen | Reads Windows. Writes the clipboard, and turns the virtual screen on or off. Installs its driver only when you run that step |
| `hesper-config` | Settings and history | One SQLite file |
| `apps/host` | Joins everything, and serves the page | Yes |
| `engine/` | Sunshine at a fixed version, plus our patches | Yes |

The first three have no clock, files or network, so their tests replay minutes of bad connection in milliseconds.

## One decision, start to end

1. The engine counts frames sent, frames the Client could not rebuild, and bytes. It measures the delay on the control connection, ten times a second.
2. Ten times a second it sends the totals to the Host.
3. The Host keeps half a second of history and chooses a bitrate. One high delay is not enough to lower it: the delay must still be high a second later or keep rising. If lowering doesn't help, the longer delay is simply the route, and Hesper accepts it. If that is too little for clear frames, it asks for fewer of them, then for a smaller picture.
4. If the encoder uses another bitrate, the Host sends the new one. A lost command is simply sent again with the next sample.
5. The encoder uses it from the next frame. The stream does not restart. For a new picture size, only the encoder starts again.

## Shared files

Files don't use the stream. The Host opens a second small page on port 47801, only on this PC's Tailscale address and only while sharing is on. So it works in any browser, without a stream, and a large file can't hold up the mouse.

- A file is sent in pieces of 8 MB. After a break, the device asks how much arrived and goes on from there. If Hesper itself restarts, the unfinished file starts again.
- While someone streams, all transfers together get a quarter of the current video bitrate (at least 250 kbps), so that the picture keeps its room.

## The virtual screen

A laptop with a closed lid has no screen, and Windows then has nothing to capture. An optional driver, [Virtual Display Driver](https://github.com/VirtualDrivers/Virtual-Display-Driver), adds one.

- `install.ps1 -VirtualScreen` installs it. Nothing else does. After Hesper is installed, run the copy that ordinary programs can't change, in PowerShell as administrator:

  ```powershell
  & "$env:ProgramFiles\EOSIA\Hesper Updates\current\install.ps1" -VirtualScreen
  ```
- The fastest chip draws it. On a laptop with an NVIDIA chip, NVENC should then encode the stream, because the engine uses the encoder of the chip that draws the screen.
- When no real screen is on, Windows uses the virtual one. If it doesn't, Hesper turns it on.
- When a real screen comes back, Hesper turns the virtual one off, but never during a stream. If you turn it on yourself, it stays.

## Languages

Hesper's page and the page for shared files are in English and Arabic. The first time they follow the browser, and a button at the bottom changes it. The Host always speaks English; `apps/host/web/arabic.js` has the Arabic for each sentence, also for the Host's own messages. A sentence without Arabic stays English. The tray menu is in Arabic when Windows is. Both apps have English, French and Arabic, and follow the device or their own setting. The streaming screen is never mirrored. The installer is in English only.

## Specification parts covered by Sunshine and Moonlight

Capture, encoding, decoding, transport, input, sound, pairing and encryption. See [decision 0001](adr/0001-open-source-on-sunshine-and-moonlight.md).

## Installer programs

`Install Hesper.exe` and `Install Hesper app.exe` come from `installers/setup`. Each carries the whole package and needs only what Windows 10 (1903 or newer) and 11 already have.

- **The window has no administrator rights.** On the PC, pressing Install starts a second copy that does, after Windows asks. It unpacks into `Program Files\EOSIA\Hesper Setup`, where ordinary programs can't change the files, runs the package's own `install.ps1`, and removes that folder. It only reports to the window and takes no orders from it.
- **The light in the first bar** is the share of the steps that are finished. It waits at the engine, because Windows does not say how far that is.
- **Updates** still use the zip files.
