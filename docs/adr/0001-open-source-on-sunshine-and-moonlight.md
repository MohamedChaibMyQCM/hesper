# 0001. Open source, built on Sunshine and Moonlight

Date: 26 December 2026. Status: accepted. Answers D-4 in the specification.

**Context.** Hesper could be closed, with our own streaming engine, or open, starting from Sunshine and Moonlight. See [the comparison](../OPEN-OR-CLOSED.md) and [our tests](../test/RESULTS.md).

**Decision.** Open source, under GPL-3.0.

- Sunshine is pinned to one version, with our changes as patches in `engine/patches/`.
- Everything that decides or explains (bitrate, path, diagnostics, sessions, interface) is our own code, outside the engine.
- Moonlight stays unchanged until we need something it can't do.

**What follows**

- The specification's crates for capture, encoding, decoding, transport, input, audio and display are covered by the engine and Moonlight. We don't write empty versions of them.
- Anyone may copy and change Hesper. The name, logo, service and speed are what set us apart.
- We must be able to carry our patches ourselves: Sunshine may never accept them. Small patches keep that cheap.
