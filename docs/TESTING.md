# Testing

```powershell
cargo test --workspace
```

| What | Where |
| --- | --- |
| Bitrate on simulated networks: a relay that drops the excess, a router that queues it, random loss, a halved connection, 2.5 Mbps | `crates/hesper-quality/tests/networks.rs` |
| Host decisions, several streams, limits, history | `apps/host/src/brain.rs` |
| Page protection: key, address, bad settings | `apps/host/src/web.rs` |
| Messages, including broken ones | `crates/hesper-engine/src/lib.rs` |
| Real encoders changing bitrate | Intel: `engine/tests/`. NVIDIA: `test_hesper_nvenc.cpp` in patch 0003. [Results](test/ENCODERS.md) |
| The engine patch | `tests/unit/test_hesper_link.cpp` in the patch, run by the engine build |

## Try the Host without a stream

A stand-in engine plays a connection that falls from 40 to 6 Mbps after 20 seconds and returns after 50:

```powershell
cargo run -p hesper-host --example fake_engine
```

In a second terminal:

```powershell
cargo run -p hesper-host
```

## Stream this PC to itself

This uses the real engine, encoder, Moonlight protocol and Host, through a connection that drops from 40 to 5 Mbps and returns. The engine runs from a temporary folder on its own ports, so an installed Sunshine is not touched. The screen must be on, and a moving picture covers it for 90 seconds. It needs Python, `ffplay` and `openssl`.

```sh
bash tests/stream/build.sh <moonlight-common-c folder> client.exe    # MSYS2 UCRT64 shell
python tests/stream/run.py <engine build folder> client.exe target/release/hesper-host.exe
```

Add `--fixed` to see the same connection without our bitrate control.

**Status, 26 December 2026:** not completed yet. The engine started and the Host connected to it, but Windows refused the screen capture because no screen was on.

## Real tests

[The test plan](test/TEST-PLAN.md) and [the first results](test/RESULTS.md).
