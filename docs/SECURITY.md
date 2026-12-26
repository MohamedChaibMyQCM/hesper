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
| The link is used to do harm | It accepts a bitrate, kept in safe limits, one of the screens that are on, and answers about devices. Those answers need an administrator of this PC, as installing the engine does | Hesper patch |
| Copied text reaches someone else | It travels only on an encrypted stream to a paired device, and only while sharing is on. On the PC, only the Host of an administrator can use it. Text that a password manager marks as private is not sent. No log contains copied text | Hesper |
| A device reads or damages other files | File sharing is off until you switch it on. It gives one folder, `Downloads\Hesper`: a device can add files and get files, but not change, replace or delete one. Names from a device are cleaned, and a path never reaches the disk | Hesper Host |
| Someone else opens the shared folder | The page listens only on this PC's Tailscale address. A device joins with an 8-digit code from Hesper's page, which works once, for 5 minutes, and ends after 5 wrong tries. After that it has its own random key, which its browser keeps. "Remove" also stops a running transfer | Hesper Host |
| A received file does harm | Windows gets the same warning mark as for a download, where the disk can keep it. Shortcuts and similar files, which Windows reads as soon as a folder is shown, get a "_" at the end of their name. Hesper never opens a received file. It does not scan for viruses | Hesper Host |
| A device floods Hesper | Hesper's own small web server: at most 16 KB before a request is understood, 10 seconds to send it, 16 connections for each device and 64 in all | Hesper Host |
| Another program pretends to be the engine | The Host only accepts a link that belongs to Windows or its administrators, and lets the other side identify it but not act as it | Hesper Host |
| An approved app hides something else | Hesper offers only programs from the Start menu and the desktop that start without arguments, and Steam games, and shows which file each one starts. The engine refuses anything else, and starts them as you, not as administrator | Hesper Host and patch |
| Someone comes in unnoticed | "What happened" on Hesper's page: devices that asked, were accepted or removed, wrong numbers, streams, files, and switched sharing. It also shows a device that was accepted outside Hesper or while Hesper was closed | Hesper Host |
| A false or changed update | An update must be signed with the release key, for this kind of PC, and newer than the installed version. An administrator process copies it to a folder that ordinary programs can't change, and checks it there. It starts nothing through settings that ordinary programs can change | Hesper Host |
| An update breaks Hesper | If the installer fails, or the new version or the engine does not start, the version before is installed again. You can also go back yourself | Hesper Host |
| A false driver for the virtual screen | The installer accepts one exact file, by its SHA-256, and checks it where ordinary programs can't change it. Windows checks the signature and asks you about the publisher. Its settings are in Program Files, because every account may make a folder directly on C: | Installer |
| Another account changes the files that the installer runs | The installer stops if other accounts can change its folder. For later steps, run the copy that it keeps in Program Files | Installer |
| A website reads or changes Hesper's page | It listens on 127.0.0.1 only, checks the address, and needs a random key that is new at each start | Hesper Host |

## What Hesper stores

Settings and the last 500 session summaries, in `%LOCALAPPDATA%\EOSIA\Hesper\hesper.db`. No pictures or keystrokes. The list "What happened" has names of devices and files, and the address of a device without a known name. It keeps up to 500 lines of each kind, and you can clear it. A paired list of names is kept to notice changes. Devices that use the shared folder are kept there with their name, the date, and a fingerprint of their key, not the key itself. Nothing of this is sent anywhere.

Hesper asks GitHub for a new version only when you press "Look for updates", or once a day if you switch that on. GitHub then sees your internet address.

The problem report is made only when you ask for it, and shown before you share it. A test checks that it has no device names, addresses or account name.

## Known limits

- **A program already running as you** can use the engine link, or read the page's key from the browser. If you are an administrator, that includes pairing a device of its own, without the password Sunshine's page asks for. A paired device can also use the administrator prompts that Windows shows on the screen. So check "Your devices" on Hesper's page now and then.
- A program with administrator rights can still pretend to be the engine, and change the list "What happened". Any program running as you can change that list too, because it is a file of yours.
- **"Connect before sign-in" lets paired devices reach the Windows sign-in screen** after a restart. It is off until you switch it on. Windows still asks for the password or PIN.
- **The virtual screen is optional and made by others.** We read the source of that version, but did not build the driver ourselves. It lets any program on this PC change its settings, such as the number of virtual screens. That can disturb the picture; it gives no access to files or to other accounts.
- **The list of apps is for convenience, not a wall.** A paired device can also open the desktop, and from there everything you can open. To keep a device out, remove it.
- On your home network without Tailscale, Sunshine encrypts control messages. Whether video is encrypted depends on its settings.
- **While the clipboard is shared, a paired device sees each text you copy on the PC,** also one that you didn't mean to share. Not every password manager marks its text as private. The switch is on Hesper's page and in both apps.
- **The page for shared files uses http, not https.** Tailscale encrypts the connection between the devices, but the browser says "Not secure". Another program on the same device could still read it.
- **Every device you let into the shared folder sees all files in it.** It could also fill the disk, down to the last 2 GB.
- No review by an outside expert has been done yet. An [internal one](test/RESULTS.md#internal-security-review-26-december-2026-1045) by a second AI reader found eight problems, and a [second one](test/RESULTS.md#arabic-and-a-second-security-review-26-december-2026-1145), of the newer parts, found nine. All are fixed.
- **Updates are not active yet:** the [release key](RELEASING.md) does not exist. Whoever gets that key and its password can install programs on every PC with Hesper.
- Another account on the PC can keep an update from being installed, by holding one of its files open. The page then says so. It can't change the update.
- A program already running as you can change the unpacked files, or your PowerShell profile, before you run the installer as administrator.
- Someone who controls the connection can hide a new version, but can't deliver a false one.
- Programs have no Windows signature yet, so Windows will warn about them.
