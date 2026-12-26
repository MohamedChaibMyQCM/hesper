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
| `adjustable` | `false` if this encoder refused a change |
| `rtt_ms` | Round-trip time, 0 until measured |
| `frames_sent`, `frames_lost`, `bytes_sent` | Totals since the stream started. Bytes include repair data |
| `peer` | The Client's address, empty until known |

Without a stream, once a second: `{"type":"idle","at_ms":1000}`.

When a list of devices changes, and once at the start:

- `{"type":"waiting","devices":[{"id":"...","name":"Pixel 9","address":"100.64.0.2"}]}`: devices that show a number and wait. The name is whatever the device says, so never trust it.
- `{"type":"paired","devices":[{"id":"...","name":"My phone"}]}`: newest first. A list that would not fit on a line is cut.

After `pair`, `refuse` or `forget`: `{"type":"answer","id":"...","ok":false,"why":"wrong-number"}`. Other reasons: `not-allowed`, `busy`, `gone`.

## Host to engine

| Message | Meaning |
| --- | --- |
| `{"type":"bitrate","id":1,"kbps":8000}` | Use this bitrate. The engine keeps it between 500 and `max_kbps` |
| `{"type":"bitrate","id":1,"kbps":3000,"fps":30}` | The same, and send at most this many frames a second. The engine keeps it between 10 and the agreed `fps`. Each frame may then be larger, so the connection still carries `kbps` |
| `{"type":"bitrate","id":1,"kbps":900,"fps":30,"width":960,"height":540}` | The same, with a smaller picture. The engine accepts even sizes from a quarter of the agreed size up to the agreed size, and ignores others. It starts only the encoder again: the stream, the mouse and touch go on as before |
| `{"type":"pair","id":"...","pin":"0412","name":"My phone"}` | Accept a waiting device. One at a time; the answer can take 10 seconds |
| `{"type":"refuse","id":"..."}` | Turn a waiting device away |
| `{"type":"forget","id":"..."}` | Remove a paired device and end its stream |

The last three work only if the person running the Host is an administrator of this PC. The engine ignores anything it does not understand.

## Rules

- Totals, not differences, so a lost message loses nothing.
- Both sides ignore unknown fields and types. A change that breaks this needs a new `v`.
- A line longer than 16 KB (to the Host) or 4 KB (to the engine) ends the connection.

## Where lost frames come from

Moonlight already reports them on the control connection, so no Client change is needed: a report for each frame with missing packets (`0x5502`), and a request for a new reference when a frame could not be shown. A frame counts once, and only if the repair data was not enough.

A request for a completely fresh picture names no frame, so it counts as one, unless a report already covers it. On a very weak connection it can be the only sign: large frames arrive in pieces, and Moonlight reports the piece that came through, not the one that is missing.

## Which Clients can follow a change of size

A Client that can do it adds `hesperResize=1` when it starts or resumes a stream. The Hesper apps do; on Android, only if the phone's decoders support it. Plain Moonlight does not, so it always gets the agreed size, with bitrate and frame rate still adapting.

## Sound

High quality stereo sound takes about 0.9 Mbps with its repair data, which is most of a very weak connection. The engine lowers it by itself: to 96 kbps when the video gets less than 4 Mbps, and to 48 kbps below 1.5 Mbps. It returns when there is clearly room. The Host is not involved.

## On Linux, for tests

The Hesper engine is for Windows. On Linux the link stays off unless `HESPER_LINK` names a path. Then the engine opens a Unix socket there that only its own user can use, reports streams, and accepts `bitrate`. It has no lists of devices.
