# EOSIA Hesper: product and technical specification

**Your own computer, from wherever you are.**

| | |
| --- | --- |
| Document | HESPER-TECH-SPEC-001 |
| Version | 1.1, 26 December 2026. Replaces NEXUS-TECH-SPEC-001 v1.0 |
| Status | Engineering baseline. Development started on 26 December 2026; see [the roadmap](ROADMAP.md) |
| Product | Private remote access to your own PC: workstation, games and full desktop |
| First platform | Windows 11 |
| Architecture | Host and Client, local-first, modular |
| Deployment | Self-hosted, one user |

**How to read this.** "Must" is a requirement. Performance figures are targets to test, not promises. Items marked **[Open]** need a decision and are collected in section 24. Section 25 lists what changed from version 1.0.

**Names.** This document says *Host* for the app on the powerful computer and *Client* for the app on the device you carry. The proposed public names are Hesper Home and Hesper Away. The proposed internal project name is EOSIA Venus. These three are not final.

## Contents

- **Product:** 1 Summary · 2 Principles · 3 Requirements · 4 Not in the first release
- **System:** 5 Architecture · 6 Streaming · 7 Input · 8 Audio · 9 Network · 10 Security · 11 Sessions · 12 Hardware · 13 Display
- **Experience:** 14 Interface · 15 Installation · 16 Diagnostics
- **Delivery:** 17 Technology · 18 Existing software and licences · 19 Testing · 20 First milestone · 21 Roadmap · 22 Repository and documents · 23 Risks and success measures · 24 Open decisions · 25 Changes

---

# Product

## 1. Summary

Hesper turns a powerful computer you already own into a private workstation you can use from another device, anywhere, without renting cloud GPUs or running complex infrastructure. Your hardware, GPU, applications, games and files stay at home. Hesper provides the way in.

**Mission.** Make a powerful personal computer usable from anywhere, with an experience close to sitting in front of it.

**What the first release must prove.** A user can install Hesper on a powerful Windows laptop, pair another device, leave the laptop at home, and securely use its games and work applications from another network without configuring complicated infrastructure. Everything else builds on this.

### 1.1 Problems to solve

1. Remote desktops are often slow and look poor.
2. Game streaming and remote access are hard to set up.
3. Connections are unreliable across different networks.
4. Gaming, work and administration need separate tools.
5. There is no unified, secure and easy personal cloud computer.

### 1.2 Main uses

1. Interactive gaming.
2. Professional and productivity applications.
3. The full remote desktop.

### 1.3 What sets it apart

- **Intelligent configuration.** Detects hardware, network, displays and codecs, then picks the best settings.
- **Adaptive streaming.** Changes the bitrate in real time, all through the session, so the picture keeps moving when the connection gets worse. This is a core promise (6.5).
- **One experience on every device.** Windows first, then macOS, Linux, Android and eventually iOS.
- **Nothing exposed.** No public control panel, authenticated pairing, encrypted transport, device identities that can be revoked.
- **True plug-and-play.** Installation, driver checks, pairing, diagnostics and recovery in one application.
- **One set of modes.** Switch between Gaming, Workstation and Hybrid without separate remote-access applications.

### 1.4 Reference hardware

The main development and validation machine:

| Component | Specification |
| --- | --- |
| Device | Lenovo Legion Y7000P 2025 |
| CPU | Intel Core i9-14900HX |
| GPU | NVIDIA RTX 5070 Laptop, 8 GB GDDR7 |
| Memory | 32 GB |
| Display | 2560 × 1600, 240 Hz |
| Internet | 500 Mbps down, 100–300 Mbps up |
| System | Windows 11 |

## 2. Principles

- **Local-first.** Computing happens on the user's own hardware.
- **Remote-native.** Remote access is the main use, not an extra.
- **Security-first.** No administrative or streaming interface is open to the public internet.
- **Hardware-aware.** Use the GPU to encode, decode and accelerate wherever it can.
- **Plug-and-play.** Configure automatically wherever technically possible.
- **Modular.** Streaming, networking, device management and application control can each be replaced.

Hide engineering complexity from ordinary users. Keep advanced controls available to those who want them.

**What we build and what we reuse**

| Decision | Position |
| --- | --- |
| Build our own product | Yes |
| Own the user experience and orchestration | Yes |
| Build our own video codec | No |
| Build our own networking protocol now | No |
| Support existing streaming engines at first | Yes |

We own the architecture, Host and Client applications, session manager, hardware layer, configuration engine, diagnostics, installer and product experience. At first we rely on proven media and networking technology.

## 3. Requirements

### 3.1 Functional

| ID | Name | Requirement |
| --- | --- | --- |
| FR-001 | Host registration | The Host must identify itself and register its hardware capabilities automatically. |
| FR-002 | Device pairing | Users must be able to pair remote devices through a secure authentication procedure. |
| FR-003 | Desktop streaming | The system must stream the complete interactive Windows desktop. |
| FR-004 | Game streaming | The system must support full-screen games and applications with hardware-accelerated graphics. |
| FR-005 | Application launch | Users must be able to launch approved applications remotely. |
| FR-006 | Input | The system must transmit keyboard, mouse movement and clicks, mouse wheel, gamepad input and supported controller feedback. |
| FR-007 | Audio | The system must capture and stream system audio. |
| FR-008 | Adaptive streaming | **Core.** The system must adapt the bitrate in real time, without the user doing anything and without restarting the stream. It must also adapt resolution, frame rate and codec to the network and the Client. |
| FR-009 | Connectivity | The system must work across different networks, including NAT and restrictive firewalls where technically possible. |
| FR-010 | Diagnostics | Users must be able to see connection quality, network type, encoding performance and session statistics. |
| FR-011 | Recovery | The system must recover from temporary network interruptions and reconnect when possible. |
| FR-012 | Power | The Host must support configurable power policies, wake-up and recovery after restart. |
| FR-013 | Device management | Users must be able to authorize, revoke and manage their devices. |
| FR-014 | Updates | Host and Client must support controlled automatic updates and rollback. |

### 3.2 Non-functional

| Requirement | First target |
| --- | --- |
| Host overhead | Lowest practical CPU and GPU use |
| Streaming | 60 fps baseline |
| High refresh | 120 or 144 fps where supported |
| Resolution | 1080p, 1440p and 4K |
| Audio | Stereo baseline, surround where supported |
| Security | Encrypted transport |
| Availability | Recovers from temporary network failures |
| Installation | Guided setup and automatic configuration |
| Session model | One interactive user session |
| Data ownership | Local by default |

Actual performance depends on the Host, the Client, the network path and codec support.

## 4. Not in the first release

Hesper will not at first:

- become a public cloud gaming provider;
- host several independent users at once;
- rent GPU capacity to third parties;
- replace Windows;
- build a new GPU encoder or video codec;
- reimplement a full VPN protocol;
- support every operating system on day one;
- provide unrestricted remote shell access.

It also avoids Kubernetes, cloud databases, microservices and a permanent central backend. This is a personal product, not a multi-tenant service.

---

# System

## 5. Architecture

Hesper has two applications, Host and Client, and shared parts used by both.

| Product part | Contains |
| --- | --- |
| Hesper Host | The application on the powerful computer |
| Hesper Client | The application on the remote device |
| Core | Shared application and session logic |
| Network | Secure device connectivity |
| Streaming | Video, audio and input transport |
| Control Plane | Configuration, orchestration, telemetry and updates |

The code is divided into seven subsystems:

| Subsystem | Responsibilities |
| --- | --- |
| Host Engine | Start the Host; start and stop streaming; capture the desktop; manage encoding and audio; apply input; manage applications and sessions; expose local diagnostics |
| Client Engine | Find and connect to Hosts; authenticate; negotiate capabilities; decode and render; send input; control quality; show diagnostics |
| Network Fabric | Device discovery, NAT traversal, secure connectivity, direct peer-to-peer communication, relay fallback, connection recovery |
| Session Orchestrator | Session lifecycle, application launch, display, input and audio configuration, reconnection, termination |
| Hardware Abstraction | GPU, encoder, display and audio detection; decoder capability negotiation; performance monitoring |
| Device Management and Security | Pairing, identity, authentication, encryption, authorization, session tokens, revocation, audit events |
| Control Plane | Settings and validation, telemetry, versions, automatic updates, recovery after a failed update, diagnostic bundles |

**Boundaries.** Keep these modules independent: capture, encoder, decoder, packet transport, input, audio, display, authentication, session, device management, configuration, telemetry, updates. The streaming pipeline must not depend directly on interface code.

## 6. Streaming engine

This is the most important subsystem. It decides whether Hesper feels like a real workstation or another slow remote desktop.

### 6.1 Capture

First Windows implementation:

- DXGI Desktop Duplication API, with Windows Graphics Capture as a second backend;
- frames stay on the GPU where possible;
- efficient handling of changed regions and unchanged frames;
- awareness of several monitors.

Capture backends must sit behind an abstraction so that one can be replaced without changing the rest.

**[Open] Lock screen and administrator prompts.** Windows shows these on a separate secure desktop. Microsoft documents that only a process running as LOCAL_SYSTEM can capture it. This matters because a user who is away may meet a sign-in screen after a restart. See D-1.

### 6.2 Encoding

Use NVIDIA NVENC through a dedicated encoder abstraction. Codec priority: AV1, then HEVC (H.265), then H.264 (AVC). Host and Client must negotiate the codec actually used. Do not assume that every Client can decode AV1 efficiently. **Changed on 26 December 2026 after measuring:** HEVC comes first, and the codec stays the same during a stream ([decision 0003](adr/0003-codec-chosen-when-a-stream-starts.md)).

The Host must detect the GPU model, NVENC availability, codec support, maximum resolution, encoder initialization errors and available encoding sessions.

### 6.3 Profiles

| Profile | Resolution | Frame rate | Starting bitrate |
| --- | --- | --- | --- |
| Low bandwidth | 720p | 60 fps | 5–10 Mbps |
| Balanced | 1080p | 60 fps | 15–25 Mbps |
| High quality | 1440p | 60 fps | 25–40 Mbps |
| High refresh | 1440p | 120 fps | 40–60 Mbps |
| Ultra | 4K | 60 fps | 50–80 Mbps |

These are starting points only: the controller in 6.5 changes the bitrate all the time. Stable frame delivery comes before maximum bitrate.

The profile names describe 16:9 pictures. The reference laptop is 16:10 (2560 × 1600), so profiles must keep the Host's aspect ratio.

### 6.4 Frame pipeline

Capture → frame queue → GPU processing → encoder → packetizer → secure transport → Client jitter buffer → decoder → renderer

- Avoid unnecessary copies from GPU to CPU.
- Avoid excessive buffering.
- Drop obsolete frames when appropriate.
- Keep timestamps consistent.
- Measure every stage.
- Input processing and video processing must not block each other.

### 6.5 Adaptive quality

**Why this is core.** On 26 December 2026 we streamed the Legion to a phone on mobile data with Sunshine and Moonlight, at 1080p, 60 fps and a fixed 20 Mbps setting. Still pages lost nothing. When a video played, mostly 45 to 65% of frames were lost and the frame rate fell to mostly 20 to 35 fps. The whole session went through a Tailscale relay. The encoder kept its fixed bitrate, and Moonlight only asked the user to lower it. Details: [test results](test/RESULTS.md).

**The rule.** A softer picture that moves is better than a sharp picture that breaks. The user never has to choose a bitrate.

**What the controller watches:** round-trip time and its rise, packet loss, jitter, available throughput, network congestion, decoder performance, frame decode time and render queue depth. The Client reports to the Host several times a second.

**How it reacts**

1. **Start carefully.** Begin at a moderate bitrate and climb as the connection proves itself. Do not trust a fixed starting value.
2. **Go down fast, on two signals.** Cut the bitrate when delay rises, and also when frames are lost while delay stays normal. In our test the delay stayed at 62 to 76 ms while half the frames were lost, so a controller that watches only delay would have missed it.
3. **Come back slowly.** Raise the bitrate in small steps after a stable period, so quality does not jump back and forth.
4. **Give up things in order.** Bitrate first, then resolution, then frame rate. In Gaming mode, protect frame rate; in Desktop mode, protect readable text. *Built: bitrate first, then 30 frames a second, then a picture of two thirds and then half the height, and last 15 frames a second. Frames go before size because text stays sharp that way. With "Clear before smooth" off, every frame is kept and only the size changes. Not built: a different order for each mode.*
5. **Protect input and sound.** Mouse, keyboard, controller and audio go before video when there is little room.
6. **Plan for movement.** A still page needs little; a video or game needs far more a moment later. Limit sudden bursts, so a change of scene does not flood the connection.
7. **Adapt to the route.** Measure again when the connection changes between direct and relay, or between Wi-Fi and mobile data.

Bitrate must change inside the running encoder, without a new session or a visible restart.

**First targets.** These are proposals, to be corrected by measurement.

| Situation | Target |
| --- | --- |
| Available bandwidth suddenly halves | Bitrate is under the new limit within 1 second |
| Frames lost once settled | Under 1% |
| Smallest usable stream | 720p, 30 fps at about 2 Mbps, with text still readable |
| Bandwidth returns | Quality climbs back within 10 to 20 seconds, with no visible jumping |
| User action needed | None |

## 7. Input

**Supported:** keyboard, multiple keyboard layouts, modifier keys and system shortcuts, mouse, mouse capture, game controllers, controller hot-plug.

**Path:** Client input → serialization → secure transport → Host validation → Windows input backend

Input uses its own channel, with priority over non-critical control messages. The Host must validate every event to reject malformed or unauthorized input.

**Input modes:** Desktop, Gaming, Touch and Controller.

## 8. Audio

- System audio capture and stereo streaming.
- Microphone forwarding, optional.
- Device selection.
- Audio and video synchronization.
- Automatic recovery when an audio device changes.

Audio must not be tightly coupled to the video encoder. A separate pipeline leaves room for higher quality and other capture backends.

## 9. Network

The user must not need to understand NAT, port forwarding, public IP addresses or firewalls.

### 9.1 Connection order

1. Direct connection on the local network.
2. Direct remote connection through NAT traversal.
3. Private VPN transport, optional.
4. Encrypted relay as a fallback.

### 9.2 First provider

Use Tailscale first. It provides WireGuard-based encryption and NAT traversal, and lets Host and Client communicate through a private network. Hesper must still have its own network-provider abstraction so that Tailscale can be replaced or supplemented.

**[Open] Tailscale account.** With Tailscale, both devices must join the same private network, which normally means signing in. This affects the plug-and-play promise. See D-2.

### 9.3 Relay

Relays must forward encrypted packets without holding the session decryption keys. Relay fallback must be optional and configurable. Diagnostics must clearly show a relayed connection as different from a direct one.

### 9.4 Later: a Hesper network engine

It may include device identity, STUN address discovery, ICE-style candidate negotiation, UDP hole punching, direct connectivity, relay infrastructure, quality measurement and automatic route selection. **Do not build a custom NAT traversal stack in the first release.**

## 10. Security

Security is a product requirement, not an option.

### 10.1 Identity and pairing

Every installation receives a unique device identity.

1. The Host creates a temporary pairing request.
2. The user approves it locally.
3. The Client receives an authorization for that device only.
4. Both devices establish an authenticated secure session.
5. The Host records the authorized device.

Pairing codes must expire and work only once.

### 10.2 Authentication

Required: strong device authentication, secure credential storage, session expiry and device revocation. Biometric unlock is optional on Clients that support it.

**[Open] Multi-factor authentication** is required for remote account management. The first release has no Hesper account or central backend, so this applies only if accounts are added. See D-3.

### 10.3 Transport

All network communication must be encrypted and authenticated:

- WireGuard, through the first Tailscale integration;
- authenticated TLS for management and pairing;
- secure media transport with replay protection;
- authorization for each session.

### 10.4 Host protection

- No administrative interface open to the public.
- No unauthenticated remote shell.
- No unrestricted file access by default.
- No arbitrary command execution through the streaming protocol.
- Restricted application launching.
- Audit logs.
- Validation of all remote input and control messages.

Run as few privileged components as possible. Any elevated input or service operation must pass through a narrow, authenticated interface.

### 10.5 Threat model

| Threat | Mitigation |
| --- | --- |
| Unauthorized device | Pairing and device authorization |
| Stolen session token | Short-lived credentials and revocation |
| Network interception | End-to-end encryption |
| Malicious Client | Input and API validation |
| Compromised relay | Encryption before the relay |
| Compromised Host | Least privilege and service isolation |
| Malicious update | Signed update packages |
| Brute-force pairing | Rate limits and expiry |

## 11. Sessions

### 11.1 Types

| Type | Provides |
| --- | --- |
| Gaming | Resolution and refresh rate suited to games, controller support, low-latency settings, full screen |
| Workstation | Full desktop, keyboard and mouse, several monitors, clipboard, application switching |
| Hybrid | Desktop and application streaming, background tasks, flexible interaction |

### 11.2 States

IDLE → DISCOVERING → AUTHENTICATING → CONNECTING → NEGOTIATING → STREAMING → RECONNECTING → TERMINATED

The arrows show the usual order. RECONNECTING returns to NEGOTIATING when the network comes back, and any active state can end in TERMINATED. Every transition must be logged and observable.

### 11.3 Recovery

When the network fails:

1. Pause transmission.
2. Keep processes on the Host running.
3. Try to reconnect.
4. Negotiate network and codec settings again.
5. Restore the interactive session.
6. Tell the user if recovery fails.

**Never close the user's game or application only because the connection dropped.**

## 12. Hardware

The hardware layer must not tie the application to one GPU maker.

- **First:** NVIDIA NVENC, Windows display capture, hardware-accelerated decoding on the Client.
- **Later:** AMD AMF, Intel Quick Sync, software encoding as a fallback, more hardware decoders.

**Capability profile.** The Host should report CPU, GPU, video memory, encoder, codecs, active displays, maximum resolution, refresh rates, audio endpoints, memory pressure and, where available, temperature.

## 13. Display

Required: native display detection, remote resolution selection, aspect-ratio preservation, refresh-rate negotiation, monitor selection, display switching, HDR capability negotiation and optional virtual display support.

**Virtual display (later, critical for laptops).** The Host should be able to create a remote display when no monitor is connected or the laptop lid is closed. The driver must be optional, signed, and installed only after the user explicitly agrees.

---

# Experience

## 14. Interface

Ordinary use must not look like an engineering dashboard. There are three levels, and basic setup must never need the third.

| Level | Shows |
| --- | --- |
| Home | Host online or offline, available devices, last session, Connect button, connection quality, current Host mode |
| Session | Resolution, frame rate, bitrate, latency, connection type, codec, full-screen switch, controller status, audio status, Disconnect |
| Advanced | Encoder settings, capture backend, network diagnostics, connection path, GPU use, frame-time statistics, logs, session history, hardware capabilities |

### 14.1 Connection signal

The Hesper H shows the connection. Shape carries the meaning, so it must read without colour.

| Signal | Shape | Session state |
| --- | --- | --- |
| Ready | Two bars and a light | IDLE, with the Host reachable |
| Reconnecting | Both sides reach towards the light | DISCOVERING to NEGOTIATING, and RECONNECTING |
| Direct | A line joins both sides | STREAMING on a direct path |
| Relay | The line passes through a ring | STREAMING through a relay |
| Offline | The light is gone | Host not reachable |

During a first connection, the words beside the signal say "Connecting".

### 14.2 Words

Say what happened and what the user can do. Write "Your game is still running at home", not "Session persistence enabled". Colours, type and logo rules are in the brand page (`site/`) and `tokens.css`.

## 15. Installation

### 15.1 Host installer

A single installer must:

1. check Windows compatibility;
2. detect CPU and GPU;
3. detect NVIDIA drivers;
4. check available storage;
5. install required runtime dependencies;
6. install the Host service;
7. install the user interface;
8. configure Windows Firewall;
9. configure secure network connectivity;
10. test capture and encoding;
11. register the Host;
12. show a pairing code.

### 15.2 Client installer

A single installer must:

1. detect the operating system;
2. install required decoding components;
3. create the device identity;
4. connect to the Host;
5. negotiate compatible capabilities;
6. start a session.

### 15.3 First run

Target: a technically competent user installs both applications, pairs the devices and starts a first remote session in about five minutes on a normal network. This must be tested; it is not a promise.

### 15.4 Repair

The installer must support repair, uninstall, clean reinstall, version rollback, diagnostic export and dependency repair.

## 16. Diagnostics

Performance problems must be understandable.

**Live figures:** network round-trip time, jitter, packet loss, incoming bitrate, encoder latency, decoder latency, render latency, frames per second, dropped frames, GPU use, CPU use, memory use, connection type.

**Session summary.** Every session should end with one. Example of the format:

| Item | Example |
| --- | --- |
| Resolution | 2560 × 1600 |
| Frame rate | 60 fps |
| Codec | HEVC |
| Average bitrate | 35 Mbps |
| Round-trip time, packet loss, encoder latency, decoder latency | Measured values |
| Path | Direct or Relay |

**Diagnostic assistant.** It should recognise common problems and say what to do, not only show an error code: hardware encoding unavailable, Host going to sleep, no direct connection, relay in use, Client decoding overload, too little bandwidth, display capture failure, audio endpoint unavailable.

---

# Delivery

## 17. Technology

The stack favours performance, native Windows integration, easy maintenance and a small footprint. Choices are provisional until the first prototype proves its performance.

| Layer | Recommended |
| --- | --- |
| Host core | Rust |
| Client core | Rust |
| Windows integration | Windows APIs |
| Desktop capture | DXGI, Windows Graphics Capture |
| GPU encoding | NVIDIA NVENC |
| Video pipeline | FFmpeg libraries or native codec integration |
| Client interface | Qt 6 with QML |
| Networking | Tailscale at first |
| Secure communication | WireGuard-based networking, authenticated TLS |
| Local configuration | SQLite |
| Logs | Tracing, structured JSON |
| Installer | WiX Toolset |
| Updates | Signed packages |
| CI/CD | GitHub Actions |
| Testing | Rust tests, integration tests, hardware tests |

## 18. Existing software and licences

Evaluate in the first development cycle:

- **Sunshine**, as a proven host implementation or reference;
- **Moonlight**, as a proven client and interoperability reference;
- **Tailscale**, as the first connectivity provider;
- **NVIDIA Video Codec SDK**, for direct encoder integration.

The long-term aim is an original Hesper experience on an architecture we control. Do not copy upstream code or protocols blindly.

**Licence gate.** Before distributing any embedded Sunshine, Moonlight, FFmpeg or other component, audit every dependency: licence, sub-dependencies, trademark conditions and redistribution duties. Done for the first three packages on 26 December 2026, except video patents: see the [licence review](LICENCES.md).

**Decided on 26 December 2026: open source, GPL-3.0** ([decision 0001](adr/0001-open-source-on-sunshine-and-moonlight.md)). Sunshine and Moonlight are published under GPL-3.0. If Hesper includes or is built from their code and is then distributed, the combined work generally has to be offered under the GPL too.

References: [Sunshine configuration](https://docs.lizardbyte.dev/projects/sunshine/latest/md_docs_2configuration.html) · [Sunshine setup](https://docs.lizardbyte.dev/projects/sunshine/v2026.516.143833/md_docs_2getting__started.html) · [Moonlight](https://github.com/moonlight-stream/moonlight-qt) · [Desktop Duplication API](https://learn.microsoft.com/en-us/windows-hardware/drivers/display/desktop-duplication-api) · [DuplicateOutput and the secure desktop](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/nf-dxgi1_2-idxgioutput1-duplicateoutput) · [Tailscale connectivity](https://tailscale.com/docs/reference/device-connectivity)

## 19. Testing

| Kind | Covers |
| --- | --- |
| Unit | Session state machine, configuration validation, device identity, authentication, input serialization, network state, adaptive bitrate logic |
| Integration | Host and Client pairing, encoder initialization, capture and streaming, audio synchronization, input forwarding, device disconnection, reconnection, updates |
| Network | Low bandwidth, bandwidth that drops and returns during a session, high latency, packet loss, jitter, NAT restrictions, Wi-Fi roaming, connection interruption, relay fallback |
| Hardware | NVIDIA, AMD and Intel GPUs; different Windows versions, display configurations and hardware decoders |

**The first production candidate must have:**

1. secure pairing;
2. successful remote connection;
3. full desktop interaction;
4. hardware encoding;
5. hardware decoding where supported;
6. audio streaming;
7. gaming input;
8. connection diagnostics;
9. reconnection after a temporary failure;
10. clean installation and uninstallation;
11. no publicly exposed management interface;
12. signed release files.

Performance limits must be measured and documented on a defined test matrix before release. Hesper is not ready for production because a local video stream works. It must survive real networks, restarts, device changes, failed updates and authentication problems.

## 20. First milestone: Hesper Alpha 0.1

Build one complete vertical slice before implementing every module.

**Done when we can:**

1. install the Host on the Lenovo Legion;
2. automatically detect the RTX 5070 and its NVENC codecs;
3. install the Client on another computer;
4. pair the two devices securely;
5. connect over a different internet network;
6. stream the Windows desktop at 1080p, 60 fps;
7. send mouse and keyboard input, and hear the audio;
8. see live latency, frame rate, bitrate and connection type;
9. reconnect after a temporary network interruption;
10. keep the picture moving on mobile data by changing the bitrate in real time, without touching any setting.

**Acceptance test.** A complete remote session works without manually opening streaming ports on the home router, and Hesper reports whether the connection is direct or relayed.

**First steps:** finalize the technology stack; define the Host and Client communication contract; design the session state machine; create the repository; implement GPU and encoder detection; build the first capture, encode and Client pipeline; benchmark it on the Legion.

## 21. Roadmap

| Phase | Deliverables | Finished when |
| --- | --- | --- |
| 0. Research and validation | Architecture decisions, codec validation, Windows capture prototype, NVIDIA encoder prototype, network connectivity prototype, latency measurement framework | A reliable end-to-end local streaming prototype works |
| 1. Core streaming | Host, Client, desktop capture, NVENC, hardware decoding, input, audio, basic session management | Local desktop and game streaming is stable |
| 2. Secure remote access | Device identity, pairing, Tailscale integration, remote sessions, **real-time adaptive bitrate**, connection recovery, security controls | Access works from a different internet connection, and stays smooth when bandwidth drops |
| 3. Workstation | Application profiles, Desktop, Gaming and Hybrid modes, display management, clipboard, file transfer, several monitors | The remote workstation is useful for real work |
| 4. Plug-and-play | Unified installers, hardware detection, automatic configuration, dependency management, repair and rollback, diagnostics assistant | Installation and first session need no manual configuration |
| 5. Advanced streaming | Finer adaptive resolution and frame rate, advanced frame pacing, HDR, AV1 optimization, high refresh, virtual displays | Improvements are proven on several networks and hardware setups |
| 6. Production release | Signed builds, update system, security audit, compatibility matrix, documentation, release process, support and recovery procedures | Installation and operation are reproducible, secure and stable |

**Where Alpha 0.1 fits.** It is a thin version of phases 0, 1 and 2 together: just enough of each for one real remote session. Each phase is then completed in order.

## 22. Repository and documents

One repository, modular, without turning every module into a separate service.

**This is the full target layout.** Sunshine and Moonlight already cover capture, encoding, decoding, transport, input, audio and pairing, so those crates won't be written. What exists today is in [the architecture](ARCHITECTURE.md).

```text
hesper/
├── apps/            host · client · tray · diagnostics
├── crates/
│   ├── hesper-core          ├── hesper-session
│   ├── hesper-capture       ├── hesper-encoder
│   ├── hesper-decoder       ├── hesper-transport
│   ├── hesper-network       ├── hesper-input
│   ├── hesper-audio         ├── hesper-display
│   ├── hesper-device        ├── hesper-security
│   ├── hesper-config        ├── hesper-telemetry
│   └── hesper-updater
├── protocols/       control · media · input
├── installers/      windows-host · windows-client
├── tests/           unit · integration · network · performance · security
├── docs/            architecture · api · security · deployment · troubleshooting · user-guide
├── infrastructure/  relay · release · monitoring
└── README.md
```

| Document | Purpose |
| --- | --- |
| PRD.md | Product requirements |
| SRS.md | Software requirements |
| ARCHITECTURE.md | System architecture |
| ADR/ | Architecture decision records |
| PROTOCOL.md | Communication protocols |
| SECURITY.md | Threat model and security design |
| PERFORMANCE.md | Benchmarks and optimization |
| INSTALLATION.md | Deployment and installation |
| TESTING.md | Quality checks and acceptance criteria |
| ROADMAP.md | Development milestones |

Work with versioning, reproducible builds, automated tests, technical documentation and a real release process from the first day.

## 23. Risks and success measures

| Risk | Response |
| --- | --- |
| Windows capture limits | Several capture backends |
| NVIDIA driver differences | Capability detection and fallback |
| NAT traversal fails | Relay fallback |
| High internet latency | Adaptive streaming and route diagnostics |
| GPU overheats and slows down | Host performance monitoring |
| Laptop sleeps | Power policy and recovery |
| Codec not supported | Capability negotiation |
| Unstable virtual display | Optional feature with rollback |
| Security weaknesses | Threat modelling and security testing |
| Upstream licence limits | Dependency and legal review |

| Measure | First objective |
| --- | --- |
| First installation | Guided and automated |
| First successful connection | Under 5 minutes (target) |
| Direct connection rate | As high as possible |
| Hardware encoder | Detected automatically |
| Session recovery | Automatic when possible |
| Security | No unauthenticated remote control |
| Streaming quality | Stable, measured frame delivery |
| Client compatibility | Defined and tested matrix |
| User configuration | Minimal manual work |

## 24. Open decisions

| ID | Question | Why it matters | Suggested answer |
| --- | --- | --- | --- |
| D-1 | How does the user get past the Windows sign-in screen and administrator prompts from far away? | After a restart, the Host may be waiting at sign-in, and ordinary capture can't see that screen | Test a small LOCAL_SYSTEM service in phase 0 before promising recovery after restart |
| D-2 | Will users accept a Tailscale account? | It adds a sign-in during setup | Accept it for Alpha 0.1, then measure the setup time |
| D-3 | Will Hesper ever have its own accounts? | Multi-factor authentication needs an account to protect | No accounts in the first release |
| D-4 | May Hesper be open source? | Using Sunshine or Moonlight code brings GPL-3.0 duties | **Decided: yes.** GPL-3.0, built on Sunshine and Moonlight. See [decision 0001](adr/0001-open-source-on-sunshine-and-moonlight.md) |
| D-5 | How does a sleeping Host wake up? | A sleeping computer isn't connected to the private network, so something awake at home must send the wake signal | **Decided:** awake while plugged in, or a wake-up by its own clock at set times. At home the apps send a wake signal. From away, another PC at home can send it with `hesper-host wake` |
| D-6 | Which games will accept remote input? | Some anti-cheat systems may block virtual controllers or injected input | Keep a tested games list and publish it |

## 25. Changes from version 1.0

- **Name.** NEXUS PC is now EOSIA Hesper. Module names changed from `nexus-` to `hesper-`.
- **Shape.** The product notes, specification, decisions and first milestone are now one document. Repeated passages were merged, and chat remarks and image links removed. All 14 functional requirements keep their numbers.
- **Added.** The connection signal (14.1), wording (14.2), 16:10 pictures (6.3), how states return after a reconnection (11.2), where Alpha 0.1 fits (21), and the open decisions (24).
- **Not decided here.** Suggested answers in section 24 are proposals, not requirements.
- **After the first streaming tests, 26 December 2026.** Real-time adaptive bitrate is now a core requirement: FR-008 and 6.5 rewritten, added to Alpha 0.1, and moved from phase 5 to phase 2.
