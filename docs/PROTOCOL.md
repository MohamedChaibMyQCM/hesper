# Engine link, version 1

A local Windows named pipe, `\\.\pipe\hesper-engine`. The engine opens it; the Host connects. One JSON object per line, UTF-8.

## Engine to Host

First: `{"v":1,"type":"hello","engine":"0.1.0"}`. The Host leaves if `v` is not the version it knows.

For each stream, about every 100 ms:

| Field | Meaning |
| --- | --- |
| `type` | `"sample"` |
| `id` | Stream number, unique while the engine runs |
| `at_ms` | Time since the Host connected |
| `width`, `height`, `fps`, `codec` | What was agreed. Codec: 0 H.264, 1 HEVC, 2 AV1 |
| `max_kbps` | Highest bitrate the Client allows |
| `kbps` | Bitrate the encoder uses now |
| `now_fps` | Most frames a second sent now. Missing in older engines, and then the Host never sends `fps` |
| `now_width`, `now_height` | Picture size sent now. Missing if this Client cannot follow a change of size, and then the Host never sends `width` and `height` |
| `clipboard` | Whether the Client was told that the clipboard is shared. Missing if this Client cannot share one |
| `adjustable` | `false` if this encoder refused a change |
| `rtt_ms` | Round-trip time, 0 until measured |
| `silent_ms` | How long the Client has sent nothing. It normally speaks every 100 ms. Missing in older engines |
| `frames_sent`, `frames_lost`, `bytes_sent` | Totals since the stream started. Bytes include repair data |
| `peer` | The Client's address, empty until known |

Without a stream, once a second: `{"type":"idle","at_ms":1000}`.

When text was copied on a device: `{"type":"clip","id":1,"part":"..."}`, at most 8 for each sample. See [The shared clipboard](#the-shared-clipboard).

When the screens change, from the first stream on: `{"type":"screens","names":["\\\\.\\DISPLAY1","\\\\.\\DISPLAY5"],"now":0}`. `now` is the place in the list of the screen that is streamed. At most 16 names.

When a list of devices changes, and once at the start:

- `{"type":"waiting","devices":[{"id":"...","name":"Pixel 9","address":"100.64.0.2"}]}`: devices that show a number and wait. The name is whatever the device says, so never trust it.
- `{"type":"paired","devices":[{"id":"...","name":"My phone"}]}`: newest first. A list that would not fit on a line is cut.

- `{"type":"apps","apps":[{"name":"Desktop","desktop":true}]}`: what devices may start. `desktop` means that it only shows the desktop.

After `pair`, `refuse` or `forget`: `{"type":"answer","id":"...","ok":false,"why":"wrong-number"}`. Other reasons: `not-allowed`, `busy`, `gone`. After a change to the apps, `id` is `"app"`, with the reasons `not-allowed`, `not-valid`, `exists`, `full`, `gone` and `not-saved`.

## Host to engine

| Message | Meaning |
| --- | --- |
| `{"type":"bitrate","id":1,"kbps":8000}` | Use this bitrate. The engine keeps it between 100 and `max_kbps`. Below 500 is only for a connection where everything waits in a queue |
| `{"type":"bitrate","id":1,"kbps":3000,"fps":30}` | The same, and send at most this many frames a second. The engine keeps it between 5 and the agreed `fps`. Each frame may then be larger, so the connection still carries `kbps` |
| `{"type":"bitrate","id":1,"kbps":900,"fps":30,"width":960,"height":540}` | The same, with a smaller picture. The engine accepts even sizes from a quarter of the agreed size up to the agreed size, and ignores others. It starts only the encoder again: the stream, the mouse and touch go on as before |
| `{"type":"screen","name":"\\\\.\\DISPLAY5"}` | Stream this screen, one from the list. All streams show the same screen |
| `{"type":"clipboard","id":1,"on":true}` | Share the clipboard with this stream, or stop. Off until the Host says so, and again when the Host leaves |
| `{"type":"clip","id":1,"part":"..."}` | Part of a text that was copied on this PC. Ignored while sharing is off |
| `{"type":"pair","id":"...","pin":"0412","name":"My phone"}` | Accept a waiting device. One at a time; the answer can take 10 seconds |
| `{"type":"refuse","id":"..."}` | Turn a waiting device away |
| `{"type":"forget","id":"..."}` | Remove a paired device and end its stream |
| `{"type":"allow-app","name":"Paint","path":"C:\\...\\paint.exe"}` | Let devices start this program. Only a full path to an `.exe` without arguments, or `steam://rungameid/` and a number |
| `{"type":"remove-app","name":"Paint"}` | Take it off the list. The desktop can't be removed |

The last seven work only if the person running the Host is an administrator of this PC. The engine ignores anything it does not understand.

## Rules

- Totals, not differences, so a lost message loses nothing.
- Both sides ignore unknown fields and types. A change that breaks this needs a new `v`.
- A line longer than 16 KB (to the Host) or 4 KB (to the engine) ends the connection.

## Where lost frames come from

Moonlight already reports them on the control connection, so no Client change is needed: a report for each frame with missing packets (`0x5502`), and a request for a new reference when a frame could not be shown. A frame counts once, and only if the repair data was not enough.

A request for a completely fresh picture names no frame, so it counts as one, unless a report already covers it. On a very weak connection it can be the only sign: large frames arrive in pieces, and Moonlight reports the piece that came through, not the one that is missing.

## Which Clients can follow a change of size

A Client that can do it adds `hesperResize=1` when it starts or resumes a stream. The Hesper apps do; on Android, only if the phone's decoders support it. Plain Moonlight does not, so it always gets the agreed size, with bitrate and frame rate still adapting.

## The shared clipboard

Text only, UTF-8 with `\n` between lines, at most 65,536 bytes. The engine passes it along and never looks inside.

- **Joining.** A Client that can share adds `hesperClipboard=1` when it starts or resumes a stream. It sends nothing until it is told that sharing is on, so plain Sunshine never receives a copied text. The engine also needs an encrypted control stream.
- **Between engine and Client.** Control message `0x5510`, in both directions. The first byte is the kind: 1 a part of a text, 2 sharing is on, 3 sharing is off.
- **A part** is the number of the transfer, the length of the whole text and the offset of this part, each 32 bits big-endian, and then 1 to 1,000 bytes. On the engine link it is written as lowercase hexadecimal, because a part can end inside a character.
- **A newer text replaces an older one.** Its parts start again at offset 0, and the receiver drops what it had.
- **Who sends first.** When a stream starts, the Client sends what was copied last on it. The PC only sends what is copied from then on. When sharing is switched on again during a stream, nothing copied before is sent.
- **Private text stays.** Neither side sends what a password manager marks as private.

## Sound

High quality stereo sound takes about 0.9 Mbps with its repair data, which is most of a very weak connection. The engine lowers it by itself: to 96 kbps when the video gets less than 4 Mbps, and to 48 kbps below 1.5 Mbps. It returns when there is clearly room. The Host is not involved.

## On Linux, for tests

The Hesper engine is for Windows. On Linux the link stays off unless `HESPER_LINK` names a path. Then the engine opens a Unix socket there that only its own user can use, reports streams, and accepts `bitrate`, `screen` and the clipboard messages. It has no lists of devices.
