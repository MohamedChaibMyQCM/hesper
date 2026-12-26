# Security

Hesper gives full control of a computer. Treat every report as urgent.

**Report a problem privately** with "Report a vulnerability" in this repository's Security tab. Please don't open a public issue.

## Who protects what

| Risk | Protection | By |
| --- | --- | --- |
| Someone on the internet reaches the PC | No open ports. Only devices in your private network can reach it | Tailscale |
| A device in the network connects without permission | Pairing with a PIN, then certificates. A PIN works once: after a wrong one, the device must start again | Sunshine, Moonlight |
| A lost phone keeps its access | "Remove" on Hesper's page. It also ends a running stream | Hesper patch |
| Someone reads or changes the stream | Encrypted by Tailscale. A relay can't read it | Tailscale |
| Another computer uses the engine link | The pipe refuses remote connections | Hesper patch |
| Another account on the PC uses the link | Only the person at the PC, administrators and Windows can open it | Hesper patch |
| The link is used to do harm | It accepts a bitrate, kept in safe limits, and answers about devices. Those answers need an administrator of this PC, as installing the engine does | Hesper patch |
| Copied text reaches someone else | It travels only on an encrypted stream to a paired device, and only while sharing is on. On the PC, only the Host of an administrator can use it. Text that a password manager marks as private is not sent. No log contains copied text | Hesper |
| A website reads or changes Hesper's page | It listens on 127.0.0.1 only, checks the address, and needs a random key that is new at each start | Hesper Host |

## What Hesper stores

Settings and the last 500 session summaries, in `%LOCALAPPDATA%\EOSIA\Hesper\hesper.db`. No pictures, keystrokes, device names or addresses. Nothing is sent anywhere.

The problem report is made only when you ask for it, and shown before you share it. A test checks that it has no device names, addresses or account name.

## Known limits

- **A program already running as you** can use the engine link, or read the page's key from the browser. If you are an administrator, that includes pairing a device of its own, without the password Sunshine's page asks for. A paired device can also use the administrator prompts that Windows shows on the screen. So check "Your devices" on Hesper's page now and then.
- While the engine is stopped, such a program could pretend to be the engine. It could show false figures, nothing more.
- On your home network without Tailscale, Sunshine encrypts control messages. Whether video is encrypted depends on its settings.
- **While the clipboard is shared, a paired device sees each text you copy on the PC,** also one that you didn't mean to share. Not every password manager marks its text as private. The switch is on Hesper's page and in both apps.
- No independent security review has been done yet.
- Builds are not signed yet, so Windows will warn about them.
