# Security

Hesper gives full control of a computer. Treat every report as urgent.

**Report a problem privately** with "Report a vulnerability" in this repository's Security tab. Please don't open a public issue.

## Who protects what

| Risk | Protection | By |
| --- | --- | --- |
| Someone on the internet reaches the PC | No open ports. Only devices in your private network can reach it | Tailscale |
| A device in the network connects without permission | Pairing with a PIN, then certificates | Sunshine, Moonlight |
| Someone reads or changes the stream | Encrypted by Tailscale. A relay can't read it | Tailscale |
| Another computer uses the engine link | The pipe refuses remote connections | Hesper patch |
| Another account on the PC uses the link | Only the person at the PC, administrators and Windows can open it | Hesper patch |
| The link is used to do harm | It accepts one command, a bitrate, kept in safe limits | Hesper patch |
| A website reads or changes Hesper's page | It listens on 127.0.0.1 only, checks the address, and needs a random key that is new at each start | Hesper Host |

## What Hesper stores

Settings and the last 500 session summaries, in `%LOCALAPPDATA%\EOSIA\Hesper\hesper.db`. No pictures, keystrokes, device names or addresses. Nothing is sent anywhere.

The problem report is made only when you ask for it, and shown before you share it. A test checks that it has no device names, addresses or account name.

## Known limits

- **A program already running as you** can use the engine link, or read the page's key from the browser. It could also control your PC directly, so Hesper can't defend against it.
- While the engine is stopped, such a program could pretend to be the engine. It could show false figures, nothing more.
- On your home network without Tailscale, Sunshine encrypts control messages. Whether video is encrypted depends on its settings.
- No independent security review has been done yet.
- Builds are not signed yet, so Windows will warn about them.
