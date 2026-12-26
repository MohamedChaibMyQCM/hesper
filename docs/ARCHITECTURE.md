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
| `hesper-device` | Graphics, screens, power, services, clipboard | Reads Windows, and writes only the clipboard |
| `hesper-config` | Settings and history | One SQLite file |
| `apps/host` | Joins everything, and serves the page | Yes |
| `engine/` | Sunshine at a fixed version, plus our patches | Yes |

The first three have no clock, files or network, so their tests replay minutes of bad connection in milliseconds.

## One decision, start to end

1. The engine counts frames sent, frames the Client could not rebuild, and bytes. It reads the delay from the control connection.
2. Ten times a second it sends the totals to the Host.
3. The Host keeps half a second of history and chooses a bitrate. If that is too little for clear frames, it asks for fewer of them, then for a smaller picture.
4. If the encoder uses another bitrate, the Host sends the new one. A lost command is simply sent again with the next sample.
5. The encoder uses it from the next frame. The stream does not restart. For a new picture size, only the encoder starts again.

## Specification parts covered by Sunshine and Moonlight

Capture, encoding, decoding, transport, input, sound, pairing and encryption. See [decision 0001](adr/0001-open-source-on-sunshine-and-moonlight.md).
