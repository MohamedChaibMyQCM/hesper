"""Download the parts of Qt that the Windows app needs, from qt.io.

python client/windows/fetch-qt.py <folder>      needs: pip install py7zr

Each file is checked against the hash qt.io publishes next to it.
"""
import hashlib, io, sys, urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

import py7zr

VERSION, KIT = "6.11.3", "msvc2022_64"
SHORT = VERSION.replace(".", "")
BASE = f"https://download.qt.io/online/qtsdkrepository/windows_x86/desktop/qt6_{SHORT}/qt6_{SHORT}_{KIT}/"
WANTED = "qtbase", "qtdeclarative", "qtsvg", "qttools", "qttranslations", "d3dcompiler"


def get(path):
    with urllib.request.urlopen(BASE + path, timeout=60) as reply:
        return reply.read()


target = Path(sys.argv[1]).resolve()
for package in ET.fromstring(get("Updates.xml")).iter("PackageUpdate"):
    name, version = package.findtext("Name"), package.findtext("Version")
    for archive in (package.findtext("DownloadableArchives") or "").replace(" ", "").split(","):
        if not archive.startswith(WANTED) or "debug-symbols" in archive:
            continue
        path = f"{name}/{version}{archive}"
        data = get(path)
        if hashlib.sha1(data).hexdigest() != get(path + ".sha1").decode().split()[0]:
            sys.exit(f"{archive} is damaged. Try again.")
        with py7zr.SevenZipFile(io.BytesIO(data)) as packed:
            packed.extractall(target)
        print(f"{archive}  {len(data) >> 20} MB", flush=True)
kit = next(target.rglob("qmake.exe")).parent.parent
(kit / "bin" / "qt.conf").write_text("[Paths]\nPrefix=..\n")
print(f"Qt is in {kit}")
