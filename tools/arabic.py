"""Find sentences on Hesper's two pages that have no Arabic yet.

python tools/arabic.py

The English sentence is the key in apps/host/web/arabic.js. This reads the pages,
their scripts, and the messages that the Host sends to them.
"""
import json, re, sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "apps/host/web"
RUST = ["apps/host/src/" + f for f in ("apps.rs", "brain.rs", "devices.rs", "files.rs", "ports.rs", "power.rs", "updates.rs", "web.rs")] + [
    "crates/hesper-device/src/lib.rs", "crates/hesper-device/src/power.rs", "crates/hesper-telemetry/src/lib.rs",
    "crates/hesper-network/src/lib.rs", "crates/hesper-update/src/feed.rs", "crates/hesper-update/src/lib.rs",
    "crates/hesper-config/src/lib.rs", "crates/hesper-files/src/access.rs"]
# Names, technical words, and what only the program itself or its log sees.
SKIP = re.compile(r"^(Hesper|English|العربية|Mbps|Bearer .*|Content-.*|default-src.*|SELECT .*|INSERT .*|DELETE .*|UPDATE .*|PRAGMA .*|"
                  r"Accept-Ranges|Cache-Control|Referrer-Policy|X-.*|Set-Cookie|LOCALAPPDATA|EOSIA|Tailscale(IPs)?|WindowsPowerShell.*|"
                  r"SOFTWARE.*|NeedsLogin.*|NeedsMachineAuth|M\d.*|A device asked for a stream|Frames are moving again|No frames were sent|Settings agreed|The (device is paired|first frame was sent|engine checked .*)|BEGIN;[\s\S]*|7=7;.*|Hesper Updates|7 · Hesper|The address of a network card .*|This PC is not connected to a home network.|To wake .*|To wake this PC .*|Cargo.toml .*)$")
LOG = re.compile(r"(e?println!|\.expect|assert\w*!|note_state|\.step)\($")


def dictionary():
    text = (WEB / "arabic.js").read_text(encoding="utf-8")
    start = text.index("{", text.index("const ARABIC"))

    def once(pairs):
        keys = [k for k, _ in pairs]
        if len(keys) != len(set(keys)):
            sys.exit(f"Twice in arabic.js: {[k for k in keys if keys.count(k) > 1][0]}")
        return dict(pairs)

    return json.JSONDecoder(object_pairs_hook=once).raw_decode(text[start:])[0]


def pattern(key):
    parts = re.split(r"(\{n?\})", key)
    return "^" + "".join({"{}": "(.+?)", "{n}": r"([\d.,<]+)"}.get(p, re.escape(p)) for p in parts) + "$"


class Texts(HTMLParser):
    def __init__(self):
        super().__init__()
        self.found, self.inside = [], ""

    def handle_starttag(self, tag, attributes):
        self.inside = tag
        self.found += [v for k, v in attributes if k in ("aria-label", "placeholder", "title")]

    def handle_endtag(self, tag):
        self.inside = ""

    def handle_data(self, data):
        if self.inside not in ("script", "style") and data.strip():
            self.found.append(data.strip())


def script_texts(text):
    """Quoted texts and templates. What is filled in becomes a 7."""
    out, i = [], 0
    while i < len(text):
        c = text[i]
        if text.startswith("//", i) and text[i - 1] in " \n":
            i = text.find("\n", i)
        elif c == "/" and text[i - 1] in "(" and text[i + 1] != "/":
            i = re.compile(r"(?:\\.|[^/\\\n])+/").match(text, i + 1).end()
        elif c in "'\"`":
            start, word, i = i, "", i + 1
            while text[i] != c:
                if text[i] == "\\":
                    word += text[i + 1]
                    i += 2
                elif c == "`" and text.startswith("${", i):
                    depth, begin = 1, i + 2
                    i += 2
                    while depth:
                        depth += {"{": 1, "}": -1}.get(text[i], 0)
                        i += 1
                    out += script_texts(text[begin:i - 1])
                    word += "7"
                else:
                    word += text[i]
                    i += 1
            i += 1
            out.append(word)
        else:
            i += 1
    return out


def rust_texts(text):
    text = text.split("#[cfg(test)]")[0]
    for m in re.finditer(r'(?<![\w\'])"((?:[^"\\]|\\.)*)"', text):
        before = re.sub(r"\s+$", "", text[max(0, m.start() - 60):m.start()])
        line = text[text.rfind("\n", 0, m.start()) + 1:m.start()]
        if LOG.search(before) or line.strip().startswith("//") or before.endswith(('std::env::var_os(', 'rename =')):
            continue
        yield re.sub(r"\{[^}]*\}", "7", m[1].replace('\\"', '"'))


def main():
    words = dictionary()
    patterns = [re.compile(pattern(k)) for k in words if "{" in k]
    for english, arabic in words.items():
        count = len(re.findall(r"\{n?\}", english))
        if set(re.findall(r"\{(\d)t?\}", arabic)) != {str(i + 1) for i in range(count)}:
            sys.exit(f"What is filled in does not fit: {english}")

    def known(text):
        return text in words or text.strip() in words or any(p.match(text) for p in patterns)

    asked = []
    for page in ("index.html", "files.html"):
        texts = Texts()
        texts.feed((WEB / page).read_text(encoding="utf-8"))
        asked += [(page, t) for t in texts.found if re.search("[A-Za-z]{2}", t)]
    for script in ("app.js", "files.js"):
        texts = script_texts((WEB / script).read_text(encoding="utf-8"))
        asked += [(script, t) for t in texts if re.match(r"^[ ?]*[A-Z7][^/]*[a-z]{2}", t) and (" " in t or t[0].isupper())
                  and not re.fullmatch(r"[A-Z7][\w.-]*7[\w.-]*|[A-Z][a-z]+[A-Z]\w*", t)]
    for file in RUST:
        asked += [(file, t) for t in rust_texts((ROOT / file).read_text(encoding="utf-8")) if re.match(r"^[A-Z7][^/]*[a-z]{2}", t) and " " in t]
    missing = sorted({(f, t) for f, t in asked if not known(t) and not SKIP.match(t)})
    for file, text in missing:
        print(f"{file}: {text}")
    print(f"{len(missing)} sentences without Arabic, of {len({t for _, t in asked})}.")
    return bool(missing)


sys.exit(main())
