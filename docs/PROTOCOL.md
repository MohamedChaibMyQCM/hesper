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
| `adjustable` | `false` if this encoder refused a change |
| `rtt_ms` | Round-trip time, 0 until measured |
| `frames_sent`, `frames_lost`, `bytes_sent` | Totals since the stream started. Bytes include repair data |
| `peer` | The Client's address, empty until known |

Without a stream, once a second: `{"type":"idle","at_ms":1000}`.

## Host to engine

`{"type":"bitrate","id":1,"kbps":8000}`. The engine keeps it between 500 and `max_kbps`, and ignores anything it does not understand.

## Rules

- Totals, not differences, so a lost message loses nothing.
- Both sides ignore unknown fields and types. A change that breaks this needs a new `v`.
- A line longer than 16 KB (to the Host) or 4 KB (to the engine) ends the connection.

## Where lost frames come from

Moonlight already reports them on the control connection, so no Client change is needed: a report for each frame with missing packets (`0x5502`), and a request for a new reference when a frame could not be shown. A frame counts once, and only if the repair data was not enough.
