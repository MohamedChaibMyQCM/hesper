# Licence review

26 December 2026. A technical review of what is inside our three packages. It is not legal advice.

**Result:** every part we ship is allowed next to GPL-3.0, and each package now contains all licence texts. Video patents are still open: see below.

## One problem found and fixed

The engine contained code that is not open source. Sunshine uses a library called libvirtualhid. Most of it is MIT, but four files of its Windows part are under the "LizardByte Source-Available License", which forbids sharing them. They belong to a paid driver for virtual controllers. GPL-3.0 does not allow mixing them in, so nobody could legally have shared that engine.

[Engine patch 0008](../engine/patches) removes that Windows part and uses Windows' own mouse, keyboard, touch and pen input. No earlier package was published.

**What changes for you:** controllers use ViGEmBus, which is open source. It imitates Xbox 360 and PlayStation 4 controllers only, its author no longer develops it, and it must be installed separately. The paid driver supports more controllers, but we can't include support for it.

## What is inside

| Package | Main licences | Full list |
| --- | --- | --- |
| Host for Windows, with the engine | GPL-3.0, GPL-2.0-or-later (x264, x265), LGPL (Qt), MIT, Apache-2.0, BSD | [host.txt](../licences/host.txt) |
| App for Windows | GPL-3.0, LGPL (Qt, FFmpeg, libplacebo), MIT, Zlib, Apache-2.0 | [windows-client.txt](../licences/windows-client.txt) |
| App for Android | GPL-3.0, Apache-2.0, MIT, BSD, GPL-2.0 with the Classpath exception | [android.txt](../licences/android.txt) |

The lists come from the real builds, by `tools/licences.py`. For the engine it looks at every file that was compiled or linked, and stops at a part it doesn't know or a file that is not open source. The packaging scripts stop when a part of a package is missing from its list.

**The source.** Each Windows package contains our source as `source.zip`. The Android app has no such file yet: whoever gets the APK must also get the source. The lists say where to find the source of every other part.

## Still open

- **Video patents.** H.264 and HEVC are covered by patents, and an open source licence does not change that. The rules depend on the country, on how many copies are given out, and on whether money is involved. Ask a lawyer before a public release or a sale. AV1 was made to be free of such fees, but not every device can play it.
- **Names.** Sunshine and Moonlight are names of other projects. We say that our versions are changed and don't use their logos for Hesper. The engine's installer is still called "Sunshine" in Windows Settings.
- **Microsoft's C++ files** in the Windows app are not open source. Microsoft allows them to be shipped with a program, and GPL-3.0 treats them as part of the system.
- **At each release:** run `tools/licences.py` again, and check the new entries.
