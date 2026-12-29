"""Third-party licence texts for the three packages, from what was really built.

  python tools/licences.py host    <engine source, built> <msys64 folder>
  python tools/licences.py windows <Windows app source> <Qt folder> <package folder>
  python tools/licences.py android <Android app source>
  python tools/licences.py check   <package folder>

The first three write licences/*.txt and stop when a component has no entry here. "check" is quick and
needs no build tools: installers/windows-host/package.ps1 runs it before it makes a package.
"""
import collections
import json
import os
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "licences"
RAW = "https://raw.githubusercontent.com/"
SPDX = RAW + "spdx/license-list-data/main/text/"

# Not open source, or not allowed next to GPL-3.0. Nothing compiled into the engine may contain these.
FORBIDDEN = re.compile(r"SPDX-License-Identifier:[^\n]*(LizardByte-SAL|LicenseRef-Nvidia|Proprietary|NonCommercial|BUSL)", re.I)


class Book:
    """The parts of one package and their licence texts. A text that many parts share is printed once."""

    def __init__(self):
        self.parts, self.texts = {}, collections.OrderedDict()

    def add(self, name, version, licence, source, *texts):
        if not texts:
            sys.exit(f"{name}: no licence text")
        self.parts[name, version] = (licence, source)
        for text in texts:
            text = "\n".join(line.rstrip() for line in read(text).replace("\r", "").strip().split("\n"))
            if len(text) < 60:
                sys.exit(f"{name}: licence text looks empty")
            self.texts.setdefault(text, [])
            if name not in self.texts[text]:
                self.texts[text].append(name)

    def write(self, file, title, extra=""):
        line = "=" * 100
        out = [title, "", "Hesper itself is GPL-3.0-only: see LICENSE. It contains the parts below, each under its own licence.", extra, ""]
        for (name, version), (licence, source) in sorted(self.parts.items(), key=lambda p: p[0][0].lower()):
            out.append(f"- {name} {version}\n    {licence}\n    {source}")
        for text, names in self.texts.items():
            out += ["", line, "Used by: " + ", ".join(sorted(names, key=str.lower)), line, "", text]
        OUT.mkdir(exist_ok=True)
        (OUT / file).write_text("\n".join(out) + "\n", encoding="utf8", newline="\n")
        print(f"licences/{file}: {len(self.parts)} parts, {len(self.texts)} texts")


def read(source, cache={}):
    if isinstance(source, Path):
        return source.read_text(encoding="utf8", errors="replace")
    if source.startswith("text:"):
        return source[5:]
    if source not in cache:
        request = urllib.request.Request(source, headers={"User-Agent": "licence-check"})
        cache[source] = urllib.request.urlopen(request, timeout=60).read().decode("utf8", "replace")
    return cache[source]


def run(*command, **options):
    return subprocess.run([str(c) for c in command], check=True, capture_output=True, text=True, encoding="utf8", **options).stdout


def files(folder, pattern=r"(?i)^(licen|copying|copyright|unlicense|notice)"):
    return [f for f in sorted(folder.iterdir()) if f.is_file() and re.search(pattern, f.name)]


def crates():
    data = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc", cwd=ROOT))
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    packages = {p["id"]: p for p in data["packages"]}
    todo, seen = [i for i in data["workspace_members"]], set()
    while todo:
        here = todo.pop()
        if here not in seen:
            seen.add(here)
            todo += [d["pkg"] for d in nodes[here]["deps"] if any(k["kind"] != "dev" for k in d["dep_kinds"])]
    return [packages[i] for i in sorted(seen) if packages[i]["source"]]


def add_crates(book):
    for p in crates():
        folder = Path(p["manifest_path"]).parent
        texts = files(folder) or files(folder.parent)
        # Some have a one-line file that only names the licences, next to their full texts.
        texts = [t for t in texts if len(read(t).strip()) >= 60] or texts
        book.add(p["name"], p["version"], p["license"], p["repository"] or f"https://crates.io/crates/{p['name']}", *texts)


def add_qt(book, version, sbom, modules):
    """Qt ships a list of the third-party code inside it, with copyright lines."""
    lines = []
    for module in modules:
        for block in re.split(r"\nPackageName: ", (sbom / f"{module}-{version}.spdx").read_text(encoding="utf8"))[1:]:
            name = block.split("\n")[0]
            if "_Attribution_" not in name or re.match(r"Test|QSQLite|Platform_", name):
                continue
            licence = re.search(r"PackageLicenseConcluded: (.*)", block)[1]
            notice = re.search(r"PackageCopyrightText: (?:<text>(.*?)</text>|(.*))", block, re.S)
            if licence != "NOASSERTION":
                lines.append(f"{name.split('_Attribution_')[1]} ({licence})\n{(notice[1] or notice[2]).strip()}")
    ids = ["LGPL-3.0-only", "GPL-3.0-only", "MIT", "BSD-2-Clause", "BSD-3-Clause", "Zlib", "Apache-2.0", "Unicode-3.0", "MPL-2.0",
           "HPND-sell-variant", "HPND", "X11", "Imlib2", "FTL", "CC0-1.0", "MIT-open-group", "AFL-2.1"]
    book.add("Qt", version, "LGPL-3.0-only, with parts under other licences", f"https://download.qt.io/official_releases/qt/{version.rsplit('.', 1)[0]}/{version}/submodules/",
             "text:Third-party code inside Qt " + version + ":\n\n" + "\n\n".join(dict.fromkeys(lines)), *[SPDX + i + ".txt" for i in ids])


def host(engine, msys):
    book = Book()
    add_crates(book)
    book.add("Rust standard library", run("rustc", "--version").split()[1], "MIT OR Apache-2.0", "https://github.com/rust-lang/rust", RAW + "rust-lang/rust/HEAD/LICENSE-MIT", RAW + "rust-lang/rust/HEAD/COPYRIGHT")
    build, prefix = engine / "build", msys / "ucrt64"
    ninja = prefix / "bin/ninja.exe"
    objects = {o.strip() for o in run(ninja, "-C", build, "-t", "inputs", "sunshine.exe").splitlines()}
    used, current = set(), None
    for line in run(ninja, "-C", build, "-t", "deps").splitlines():
        if line and not line.startswith(" "):
            current = line.split(": #")[0]
        elif line.strip() and current in objects:
            used.add(Path(os.path.normpath(build / line.strip())))
    rules = (build / "build.ninja").read_text(encoding="utf8", errors="replace")
    link = re.search(r"\nbuild sunshine\.exe.*?LINK_LIBRARIES = ([^\n]*)", rules, re.S)[1].split()
    for item in link:
        if item.startswith("-l"):
            found = [f for f in (prefix / f"lib/lib{item[2:]}.a", prefix / f"lib/lib{item[2:]}.dll.a") if f.exists()]
            if not found and item != "-lgcc":
                sys.exit(f"{item}: library not found")
            used.update(found[:1])
        elif item.endswith((".a", ".obj")):
            used.add(Path(os.path.normpath(build / item)))
    bad = [f for f in used if f.suffix != ".a" and f.exists() and FORBIDDEN.search(f.read_text(encoding="utf8", errors="replace"))]
    if bad:
        sys.exit("Not open source, but compiled into the engine:\n" + "\n".join(map(str, bad)))

    where = {}  # folder that a part comes from -> name, licence, source, texts
    cpm = {}
    lock = (engine / "package-lock.cmake").read_text(encoding="utf8")
    for name, block in re.findall(r"CPMDeclarePackage\((\S+)(.*?)\n\)", lock, re.S):
        tag = re.search(r"GIT_TAG\s+(\S+)", block)
        value = tag[1] if tag else "pinned"
        if variable := re.fullmatch(r"\$\{(\w+)\}", value):
            value = re.search(r"set\(" + variable[1] + r"\s+\"?([^\s\")]+)", lock)[1]
        cpm[name.lower()] = value[:10] if re.fullmatch(r"[0-9a-f]{40}", value) else value
    deps = engine.parent / "deps2"
    git = "https://github.com/"
    for folder, name, licence, source in [
        ("glad", "glad", "MIT, with Khronos headers", "Dav1dde/glad"), ("libdisplaydevice", "libdisplaydevice", "GPL-3.0-only", "LizardByte/libdisplaydevice"),
        ("libvirtualhid", "libvirtualhid (without its Windows part)", "MIT", "LizardByte/libvirtualhid"), ("nvapi", "NVAPI headers", "MIT", "NVIDIA/nvapi"),
        ("simple_web_server", "Simple-Web-Server", "MIT", "LizardByte-infrastructure/Simple-Web-Server"), ("tray", "tray", "MIT", "LizardByte/tray"),
        ("vigemclient", "ViGEmClient", "MIT", "nefarius/ViGEmClient"), ("moonlight-common-c", "moonlight-common-c", "GPL-3.0-only", "moonlight-stream/moonlight-common-c"),
    ]:
        texts = files(deps / folder)
        if folder == "moonlight-common-c":
            texts += files(deps / folder / "enet") + files(deps / folder / "nanors")
            name, licence = "moonlight-common-c, with ENet and nanors", "GPL-3.0-only, MIT"
        if folder == "libvirtualhid":
            texts = [deps / folder / "LICENSES/MIT.md"]
        where[folder] = (name, cpm.get(folder, "pinned"), licence, git + source, texts)
    codec = next((build / "_deps").glob("nv_codec_headers*/include/ffnvcodec/dynlink_cuda.h"))
    where["nv_codec_headers"] = ("nv-codec-headers", codec.parents[2].name.removesuffix("-src").rsplit("_", 1)[1], "MIT", git + "FFmpeg/nv-codec-headers",
                                 ["text:" + codec.read_text(encoding="utf8").split("*/")[0].lstrip("/*\n ")])
    ffmpeg = next((build / "_deps").glob("ffmpeg-*/*-encode/ffmpeg"))
    ffmpeg_version = ffmpeg.parent.parent.name.removeprefix("ffmpeg-")

    system, packages = [], collections.Counter()
    for f in sorted(used):
        text = f.as_posix()
        if "/share/cmake/" in text or f.suffix in (".cmake", ".exe"):
            continue  # tools of the build, not in the program
        if text.startswith(prefix.as_posix()):
            system.append(f)
        elif "/_deps/ffmpeg-" in text:
            packages["ffmpeg"] += 1
        elif match := re.search(r"/(?:deps2|_deps)/([^/]+?)(?:-(?:build|src))?/", text):
            part = "nv_codec_headers" if match[1].startswith("nv_codec_headers") else match[1]
            packages[part] += 1
            if part not in where:
                sys.exit(f"{f}: unknown part {part}")
        elif "/third-party/" in text:
            part = text.split("/third-party/", 1)[1].split("/")[0]
            packages[part] += 1
            if part not in ("lizardbyte-common", "nvfbc"):
                sys.exit(f"{f}: unknown part {part}")
        elif not text.startswith(engine.as_posix()):
            sys.exit(f"{f}: where does this come from?")
    for part in packages:
        if part in where:
            book.add(*where[part][:4], *where[part][4])
    if packages["lizardbyte-common"]:
        folder = engine / "third-party/lizardbyte-common"
        book.add("lizardbyte-common", "pinned", "see its text", git + "LizardByte/lizardbyte-common", *files(folder))
    book.add("FFmpeg, with x264, x265, SVT-AV1, Opus, libvpl and AMF headers", ffmpeg_version, "GPL-2.0-or-later, BSD, MIT", git + "LizardByte/build-deps/releases/tag/" + ffmpeg_version,
             *[f for f in sorted((ffmpeg / "share/licenses").rglob("*")) if f.is_file()])

    # MSYS2 knows which of its packages each header and library comes from.
    names = collections.Counter()
    listing = engine.parent / "tmp/used.txt"
    listing.parent.mkdir(exist_ok=True)
    unix = [re.sub(r"^.*?/ucrt64/", "/ucrt64/", f.as_posix()) for f in system]
    listing.write_text("\n".join(unix) + "\n", newline="\n")
    drive = listing.as_posix()
    owners = run(msys / "usr/bin/bash.exe", "-lc", f"xargs -a \"$(cygpath '{drive}')\" pacman -Qo")
    for owner in re.findall(r" is owned by mingw-w64-ucrt-x86_64-(\S+) (\S+)", owners):
        names[owner] += 1
    if sum(names.values()) != len(unix):
        sys.exit(f"pacman knows {sum(names.values())} of {len(unix)} files")
    recipe = {"nlohmann-json": "json", "curl-winssl": "curl", "libssh2-wincng": "libssh2"}
    online = {"MinHook": [RAW + "TsudaKageyu/minhook/master/LICENSE.txt"],
              "libidn2": [RAW + "libidn/libidn2/master/" + n for n in ("COPYING", "COPYING.LESSERv3", "COPYING.unicode")]}
    for name, version in sorted(names):
        source = f"https://packages.msys2.org/packages/mingw-w64-ucrt-x86_64-{name}"
        if name == "qt6-static":
            add_qt(book, version.split("-")[0], prefix / "qt6-static/share/qt6/sbom", ["qtbase", "qtsvg"])
            continue
        folder = prefix / "share/licenses" / recipe.get(name, name)
        texts = online.get(name) or [f for f in sorted(folder.rglob("*")) if f.is_file()]
        book.add(name, version, "see its text", source, *texts)

    modules, todo = {}, list(json.loads((engine / "package.json").read_text())["dependencies"])
    while todo:
        name = todo.pop()
        folder = engine / "node_modules" / name
        if name in modules or not folder.exists():
            continue
        data = modules[name] = json.loads((folder / "package.json").read_text(encoding="utf8"))
        todo += data.get("dependencies", {})
        repository = data.get("repository") or {}
        repository = repository if isinstance(repository, str) else repository.get("url", "")
        repository = re.sub(r"^(git\+)?(github:)?", "", repository).removesuffix(".git")
        book.add(name, data["version"], data.get("license", "see its text"), repository or f"https://www.npmjs.com/package/{name}", *(files(folder) or [SPDX + data["license"] + ".txt"]))
    commit = (ROOT / "engine/SUNSHINE_COMMIT").read_text().strip()
    book.add("Sunshine, changed by us", commit[:10], "GPL-3.0-only", f"https://github.com/SunshineStream/Sunshine/commit/{commit}", engine / "LICENSE")
    book.write("host.txt", "Hesper Host for Windows: licences of the parts inside",
               "The names that MSYS2 uses are kept, so each source package can be found at https://repo.msys2.org/mingw/sources/")


# What each file of the Windows app belongs to. A new file must be added here.
WINDOWS = [
    (r"HesperClient\.exe|gamecontrollerdb\.txt", "Moonlight PC"), (r"Qt6.*\.dll|(qml|plugins|platforms|styles|iconengines|imageformats|networkinformation|tls|translations|generic|qmltooling)/.*", "Qt"),
    (r"(av\w+|swscale)-\d+\.dll", "FFmpeg"), (r"SDL2\.dll", "sdl2-compat"), (r"SDL3\.dll", "SDL"), (r"SDL2_ttf\.dll", "SDL_ttf"), (r"dav1d\.dll", "dav1d"),
    (r"libplacebo-\d+\.dll", "libplacebo"), (r"lib(crypto|ssl)-3-x64\.dll", "OpenSSL"), (r"opus\.dll", "Opus"), (r"AntiHooking\.dll", "Detours"),
    (r"(concrt|msvcp|vccorlib|vcruntime)140.*\.dll", "Microsoft Visual C++ runtime"),
    (r"LICENSE|NOTICE\.md|THIRD-PARTY\.txt|source\.zip|(install|setup)\.ps1|Install Hesper\.cmd|VERSION", None),
]


def owners(folder):
    found = set()
    for f in sorted(folder.rglob("*")):
        if f.is_file():
            name = f.relative_to(folder).as_posix()
            for pattern, part in WINDOWS:
                if re.fullmatch(pattern, name):
                    found.add(part)
                    break
            else:
                sys.exit(f"{name}: add it to WINDOWS in tools/licences.py, with its licence")
    return found - {None}


def windows(app, qt, package):
    book = Book()
    deps_tag = re.search(r'TAG = "(v\d+)"', (app / "setup-deps.py").read_text())[1]
    tree = json.loads(run("gh", "api", f"repos/moonlight-stream/moonlight-qt-deps/git/trees/{deps_tag}"))["tree"]
    commits = {t["path"]: t["sha"] for t in tree if t["type"] == "commit"}
    video, github = "https://code.videolan.org/videolan/", "https://github.com/"
    commit = (ROOT / "client/windows/MOONLIGHT_COMMIT").read_text().split()[0]
    book.add("Moonlight PC, changed by us", commit[:10], "GPL-3.0-only", github + f"moonlight-stream/moonlight-qt/commit/{commit}", app / "LICENSE")
    common = app / "moonlight-common-c/moonlight-common-c"
    book.add("moonlight-common-c, with ENet and nanors", "in Moonlight PC", "GPL-3.0-only, MIT", github + "moonlight-stream/moonlight-common-c", common / "LICENSE.txt", common / "enet/LICENSE", common / "nanors/LICENSE")
    book.add("qmdnsengine", "in Moonlight PC", "MIT", github + "cgutman/qmdnsengine", app / "qmdnsengine/qmdnsengine/LICENSE.txt")
    book.add("h264bitstream", "in Moonlight PC", "LGPL-2.1-or-later", github + "aizvorski/h264bitstream", app / "h264bitstream/LICENSE")
    book.add("SDL_GameControllerDB", "in Moonlight PC", "Zlib", github + "mdqinc/SDL_GameControllerDB", app / "app/SDL_GameControllerDB/LICENSE")
    for name, repo, licence, texts in [
        ("FFmpeg", "FFmpeg/FFmpeg", "LGPL-2.1-or-later", ["COPYING.LGPLv2.1", "LICENSE.md"]), ("SDL", "libsdl-org/SDL", "Zlib", ["LICENSE.txt"]),
        ("sdl2-compat", "libsdl-org/sdl2-compat", "Zlib", ["LICENSE.txt"]), ("SDL_ttf", "libsdl-org/SDL_ttf", "Zlib", ["LICENSE.txt"]),
        ("openssl", "openssl/openssl", "Apache-2.0", ["LICENSE.txt"]), ("opus", "xiph/opus", "BSD-3-Clause", ["COPYING"]), ("Detours", "microsoft/Detours", "MIT", ["LICENSE"]),
        ("dav1d", None, "BSD-2-Clause", ["COPYING"]), ("libplacebo", None, "LGPL-2.1-or-later", ["LICENSE"]), ("Vulkan-Headers", "KhronosGroup/Vulkan-Headers", "Apache-2.0 OR MIT", ["LICENSE.md"]),
    ]:
        sha = commits[name]
        base = f"{RAW}{repo}/{sha}/" if repo else f"{video}{name}/-/raw/{sha}/"
        book.add({"openssl": "OpenSSL", "opus": "Opus"}.get(name, name), sha[:10], licence, github + f"{repo}/tree/{sha}" if repo else f"{video}{name}/-/tree/{sha}", *[base + t for t in texts])
    book.add("Hanken Grotesk", "3.013", "OFL-1.1", github + "marcologous/hanken-grotesk", app / "app/res/fonts/OFL.txt")
    book.add("IBM Plex Sans Arabic", "1.101", "OFL-1.1", github + "IBM/plex", app / "app/res/fonts/OFL.txt")
    inside = "built into SDL2_ttf.dll"
    book.add("FreeType", inside, "FTL OR GPL-2.0-or-later", github + "libsdl-org/freetype", SPDX + "FTL.txt")
    book.add("HarfBuzz", inside, "MIT-Modern-Variant", github + "libsdl-org/harfbuzz", RAW + "libsdl-org/harfbuzz/HEAD/COPYING")
    inside = "built into libplacebo"
    book.add("Shaderc", inside, "Apache-2.0", github + "google/shaderc", SPDX + "Apache-2.0.txt")
    book.add("SPIRV-Tools", inside, "Apache-2.0", github + "KhronosGroup/SPIRV-Tools", SPDX + "Apache-2.0.txt")
    book.add("glslang", inside, "BSD-3-Clause and others", github + "KhronosGroup/glslang", RAW + "KhronosGroup/glslang/main/LICENSE.txt")
    book.add("fast_float", inside, "MIT OR Apache-2.0 OR BSL-1.0", github + "fastfloat/fast_float", RAW + "fastfloat/fast_float/main/LICENSE-MIT")
    book.add("Microsoft Visual C++ runtime", "14", "Microsoft's redistribution terms", "https://learn.microsoft.com/cpp/windows/redistributing-visual-cpp-files",
             "text:The files concrt140, msvcp140, vccorlib140 and vcruntime140 are Microsoft's, unchanged. They are System Libraries as section 1 of GPL-3.0 describes them, "
             "and the Visual Studio licence allows them to be shipped next to a program that needs them.")
    version = re.search(r"qtbase-([\d.]+)\.spdx", " ".join(f.name for f in (qt / "sbom").iterdir()))[1]
    add_qt(book, version, qt / "sbom", ["qtbase", "qtsvg", "qtdeclarative"])
    for part in owners(package):
        if not any(name.startswith(part) for name, _ in book.parts):
            sys.exit(f"{part}: no licence entry")
    book.write("windows-client.txt", "Hesper for Windows: licences of the parts inside",
               f"The libraries were built by https://github.com/moonlight-stream/moonlight-qt-deps/tree/{deps_tag}, which holds the exact source and changes of each.\n"
               "Qt, FFmpeg and libplacebo are separate files: you may replace them with your own builds.")


APACHE = ("Apache-2.0", [SPDX + "Apache-2.0.txt"])
ANDROID = [  # Maven group -> licence, texts, source
    (r"org\.jetbrains(\.kotlin)?:", *APACHE, "https://github.com/JetBrains/kotlin"), (r"androidx\.", *APACHE, "https://android.googlesource.com/platform/frameworks/support"),
    (r"com\.squareup\.okhttp3:", "Apache-2.0, with the Public Suffix List (MPL-2.0)", [SPDX + "Apache-2.0.txt", SPDX + "MPL-2.0.txt"], "https://github.com/square/okhttp"),
    (r"com\.squareup\.okio:", *APACHE, "https://github.com/square/okio"), (r"org\.jmdns:", *APACHE, "https://github.com/jmdns/jmdns"),
    (r"org\.bouncycastle:", "MIT", [RAW + "bcgit/bc-java/main/LICENSE.md"], "https://github.com/bcgit/bc-java"), (r"org\.jcodec:", "BSD-2-Clause", [RAW + "jcodec/jcodec/master/LICENSE"], "https://github.com/jcodec/jcodec"),
    (r"org\.slf4j:", "MIT", [RAW + "qos-ch/slf4j/master/LICENSE.txt"], "https://github.com/qos-ch/slf4j"),
    (r"com\.github\.cgutman:Shield", "MIT", [RAW + "cgutman/ShieldControllerExtensions/master/LICENSE"], "https://github.com/cgutman/ShieldControllerExtensions"),
    (r"com\.android\.tools:desugar", "GPL-2.0-only WITH Classpath-exception-2.0", [RAW + "google/desugar_jdk_libs/master/LICENSE"], "https://github.com/google/desugar_jdk_libs"),
]


def android(app):
    book = Book()
    gradle = app / ("gradlew.bat" if os.name == "nt" else "gradlew")
    listing = "".join(run(gradle, "--offline", "--console=plain", "-q", "app:dependencies", "--configuration", c, cwd=app) for c in ("nonRootReleaseRuntimeClasspath", "coreLibraryDesugaring"))
    # "1.0 -> 1.1" means that 1.1 is used everywhere.
    found = {}
    for name, old, new in re.findall(r"--- ([\w.\-]+:[\w.\-]+):(\S+)(?: -> (\S+))?", listing):
        found[name] = new or found.get(name, old)
    for name, version in sorted(found.items()):
        rule = next((r for r in ANDROID if re.match(r[0], name)), None)
        if not rule:
            sys.exit(f"{name}: add it to ANDROID in tools/licences.py")
        book.add(name, version, rule[1], rule[3], *rule[2])
    commit = (ROOT / "client/android/MOONLIGHT_COMMIT").read_text().split()[0]
    core = app / "app/src/main/jni/moonlight-core"
    common = core / "moonlight-common-c"
    book.add("Moonlight for Android, changed by us", commit[:10], "GPL-3.0-only", f"https://github.com/moonlight-stream/moonlight-android/commit/{commit}", app / "LICENSE.txt")
    book.add("moonlight-common-c, with ENet and nanors", "in Moonlight", "GPL-3.0-only, MIT", "https://github.com/moonlight-stream/moonlight-common-c", common / "LICENSE.txt", common / "enet/LICENSE", common / "nanors/LICENSE")
    version = re.search(r'OPENSSL_VERSION_TEXT "OpenSSL ([\d.]+)', "".join(f.read_text() for f in core.glob("openssl/include/**/opensslv.h")))
    book.add("OpenSSL", version[1] if version else "in Moonlight", "Apache-2.0", "https://github.com/openssl/openssl", SPDX + "Apache-2.0.txt")
    book.add("Opus", "in Moonlight", "BSD-3-Clause", "https://github.com/xiph/opus", RAW + "xiph/opus/main/COPYING")
    book.write("android.txt", "Hesper for Android: licences of the parts inside",
               "OpenSSL and Opus were built by https://github.com/cgutman/moonlight-mobile-deps")


def check(package):
    if (package / "HesperClient.exe").exists():
        parts = (OUT / "windows-client.txt").read_text(encoding="utf8")
        missing = [p for p in owners(package) if f"\n- {p}" not in parts]
    else:
        parts = (OUT / "host.txt").read_text(encoding="utf8")
        missing = [f"{p['name']} {p['version']}" for p in crates() if f"\n- {p['name']} {p['version']}\n" not in parts]
    if missing:
        sys.exit("Run tools/licences.py again. Missing or changed: " + ", ".join(missing))
    print("Every part has its licence text.")


if __name__ == "__main__":
    jobs = {"host": host, "windows": windows, "android": android, "check": check}
    if len(sys.argv) < 3 or sys.argv[1] not in jobs:
        sys.exit(__doc__)
    jobs[sys.argv[1]](*[Path(a).resolve() for a in sys.argv[2:]])
