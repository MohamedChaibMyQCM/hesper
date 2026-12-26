"""Shows Hesper's page on this PC with sample data, without the Host or an engine.

python tests/page/run.py --serve            # open it at http://127.0.0.1:47890/?state=relay
python tests/page/run.py <folder>           # saves pictures of every place and state

It serves the real files with the same rules as the Host. All numbers are made up.
Every picture is also checked: nothing may be wider than the window, and no script may fail.
"""
import json, math, re, subprocess, sys, tempfile, threading, time
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

ROOT = Path(__file__).resolve().parents[2]
WEB, PORT = ROOT / "apps/host/web", 47890
CHROME = r"C:\Program Files\Google\Chrome\Application\chrome.exe"
FILES = {"/style.css": (WEB / "style.css", "text/css"), "/files.css": (WEB / "files.css", "text/css"),
         "/app.js": (WEB / "app.js", "text/javascript"), "/files.js": (WEB / "files.js", "text/javascript"),
         "/arabic.js": (WEB / "arabic.js", "text/javascript"), "/icon.svg": (ROOT / "logo/svg/hesper-app-icon.svg", "image/svg+xml"),
         "/hanken.woff2": (ROOT / "site/fonts/hanken-grotesk-400-800-latin.woff2", "font/woff2"),
         "/arabic.woff2": (ROOT / "site/fonts/plex-arabic-500.woff2", "font/woff2")}
RULES = "default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'"
NOW = 1798300000
seen = {}


def stream(path, state="streaming"):
    quality = [18000 + 1500 * math.sin(i) if i < 60 else 4000 + (i - 60) * 240 for i in range(118)]
    points = [{"target_kbps": int(q), "sent_kbps": int(q * .8), "loss": 0, "rtt_ms": 24} for q in quality]
    return {"id": 1, "state": state, "width": 1920, "height": 1080, "fps": 60, "now_fps": 60, "now_width": 1920, "now_height": 1080,
            "codec": "HEVC", "max_kbps": 20000, "adjustable": True, "path": path, "relay": "mad" if path == "relay" else None, "seconds": 754,
            "live": {"target_kbps": 18400, "sent_kbps": 14000, "loss": .07 if path == "relay" else .001, "rtt_ms": 134 if path == "relay" else 24, "fps": 60},
            "points": points, "advice": [{"level": "note", "what": "You are connected through a relay, which can be slower.",
                                          "action": "It is still encrypted. Another network, or a cable at home, may allow a direct connection."}] if path == "relay" else []}


def sample(kind):
    streams = {"home": [stream("home")], "relay": [stream("relay")], "reach": [stream("home", "connecting")]}.get(kind, [])
    empty = kind in ("off", "ready")
    events = [("stream-began", "Galaxy S23 Ultra", ""), ("paired", "Galaxy S23 Ultra", ""), ("wrong-number", "Pixel", ""), ("file-received", "Galaxy S23 Ultra", "holiday.zip"), ("started", "", "")]
    return {
        "version": "0.1.0", "engine": None if kind == "off" else "0.1.0", "streams": streams,
        "screens": {"names": ["a", "b"] if streams else [], "now": 0}, "network": {"status": "ready", "address": "100.64.0.1"},
        "apps": {"list": None if kind == "off" else [{"name": "Desktop", "desktop": True}, {"name": "Forza Horizon 5"}, {"name": "Blender"}], "busy": False, "problem": None},
        "devices": {"waiting": [{"id": "a", "name": "Galaxy S23 Ultra", "address": "192.168.1.20"}] if kind == "waiting" else [],
                    "paired": None if kind == "off" else [] if empty else [{"id": "b", "name": "Galaxy S23 Ultra"}, {"id": "c", "name": "Work laptop"}], "asked": None, "answer": None},
        "settings": {"adaptive": True, "adapt_frames": True, "limit_kbps": 0, "keep_awake": True, "awake_hours": True, "awake_from": 480, "awake_to": 1320,
                     "share_clipboard": True, "share_files": True, "look_for_updates": False},
        "sessions": [] if empty else [{"started": NOW - 7200 * i, "seconds": 754 * (i + 1), "path": p, "average_kbps": 14200, "loss": .002, "average_rtt_ms": 24 + 30 * i} for i, p in enumerate(["home", "direct", "relay"])],
        "events": [] if empty else [{"at": NOW - 600 * i, "kind": k, "who": w, "what": x} for i, (k, w, x) in enumerate(events)],
        "advice": [{"level": "problem", "what": "The streaming engine is not running.", "action": "Restart this PC. If this stays, install Hesper again."}] if kind == "off" else [],
        "pc": {"engine": "stopped" if kind == "off" else "running", "processor": "Sample processor", "memory_gb": 32, "graphics": [{"name": "Sample graphics", "encodes": ["H.264", "HEVC", "AV1"]}],
               "screens": [{"name": "a", "width": 2560, "height": 1600, "hz": 240, "is_virtual": False}, {"name": "b", "width": 1920, "height": 1080, "hz": 60, "is_virtual": True}]},
        "files": {"address": "100.64.0.1:47801", "folder": r"C:\Users\sample\Downloads\Hesper", "problem": None, "invitation": None, "arriving": [], "devices": [{"id": "d", "name": "Galaxy S23 Ultra", "added": NOW}]},
        "power": {"before_sign_in": False, "next_wake": None, "cable": True, "wifi": False},
        "update": {"cannot": None, "doing": None, "newest": None, "looked": None, "problem": None, "previous": None}}


class Page(BaseHTTPRequestHandler):
    def log_message(self, *_): pass

    def send(self, body, kind, status=200):
        self.send_response(status)
        self.send_header("Content-Type", kind + "; charset=utf-8")
        self.send_header("Content-Security-Policy", RULES)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        url = urlparse(self.path)
        asked = {k: v[0] for k, v in parse_qs(url.query).items()}
        came = {k: v[0] for k, v in parse_qs(urlparse(self.headers.get("Referer", "")).query).items()}
        if url.path == "/":
            page = "files.html" if asked.get("page") == "files" else "index.html"
            text = (WEB / page).read_text(encoding="utf-8").replace("<script", f'<script src="/test.js?{url.query}"></script>\n<script', 1)
            self.send(text.encode(), "text/html")
        elif url.path == "/test.js":
            self.send(f"""sessionStorage.setItem('hesper-view', {json.dumps(asked.get('view', 'now'))});
localStorage.setItem('hesper-language', {json.dumps(asked.get('lang', 'en'))});
const tell = what => fetch('/seen?name={asked.get('name', '')}&what=' + encodeURIComponent(what));
addEventListener('error', e => tell('error: ' + e.message));
setTimeout(() => tell(document.documentElement.scrollWidth > innerWidth ? 'too wide: ' + document.documentElement.scrollWidth : 'fine'), 1200);""".encode(), "text/javascript")
        elif url.path == "/seen":
            seen.setdefault(asked["name"], []).append(asked["what"])
            self.send(b"", "text/plain")
        elif url.path == "/api/state":
            self.send(json.dumps(sample(came.get("state", "home"))).encode(), "application/json")
        elif url.path == "/api/files":
            self.send(json.dumps({"files": [{"name": "holiday.zip", "size": 48234567, "changed": NOW}]}).encode(), "application/json")
        elif url.path in FILES:
            file, kind = FILES[url.path]
            self.send(file.read_bytes(), kind)
        else:
            self.send(b"{}", "application/json", 404)


def picture(folder, name, size, query, light):
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as home:
        subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars", f"--user-data-dir={home}", "--window-size=%d,%d" % size,
                        f"--blink-settings=preferredColorScheme={1 if light else 0}", "--virtual-time-budget=4000", f"--screenshot={folder / (name + '.png')}",
                        f"http://127.0.0.1:{PORT}/?name={name}&{query}"], capture_output=True, timeout=50)


def main():
    server = ThreadingHTTPServer(("127.0.0.1", PORT), Page)
    if "--serve" in sys.argv:
        return server.serve_forever()
    threading.Thread(target=server.serve_forever, daemon=True).start()
    folder = Path(sys.argv[1]).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    wide, tall, phone = (1280, 900), (1280, 1250), (500, 1000)
    jobs = [(f"now-{s}", wide, f"state={s}", False) for s in ("home", "relay", "reach", "ready", "off", "waiting")]
    jobs += [(v, tall if v in ("pc", "away") else wide, f"state=home&view={v}", i % 2 == 0) for i, v in enumerate(("devices", "apps", "files", "away", "history", "pc"))]
    jobs += [("light", wide, "state=home", True), ("arabic", wide, "state=relay&lang=ar", False), ("arabic-away", tall, "view=away&lang=ar", True),
             ("narrow", phone, "state=home", False), ("narrow-arabic", phone, "state=waiting&lang=ar", True)]
    start = time.time()
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(lambda j: picture(folder, *j), jobs))
    bad = 0
    for name, *_ in jobs:
        said = seen.get(name, ["never answered"])
        right = said == ["fine"] and (folder / f"{name}.png").exists()
        bad += not right
        print("ok " if right else "BAD", name, "" if right else said)
    print(f"{len(jobs) - bad} of {len(jobs)} fine, {time.time() - start:.0f} s")
    return bad


sys.exit(main())
