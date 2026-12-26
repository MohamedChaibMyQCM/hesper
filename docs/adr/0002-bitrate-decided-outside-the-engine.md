# 0002. The Host decides the bitrate, not the engine

Date: 26 December 2026. Status: accepted.

**Context.** The bitrate must change in real time (specification 6.5). The decision could live inside Sunshine or in our own program.

**Decision.** The engine only measures and obeys. It sends figures ten times a second over a local named pipe and accepts one command: a new bitrate. The controller is a Rust library with no clock and no network access of its own.

**Why**

- Every decision can be replayed against simulated networks, in milliseconds.
- The patch to Sunshine stays small, so we can follow new versions.
- The same figures feed diagnostics and session history.
- If the Host stops, the stream continues. Since engine patch 0015 the engine then adjusts the bitrate itself, with a few simple rules.

**Cost.** One more moving part, and about 100 ms between a problem and the decision.

**Signals.** Both rising delay and lost frames. In our mobile test delay stayed near 70 ms while more than half the frames were lost, so delay alone is not enough.
