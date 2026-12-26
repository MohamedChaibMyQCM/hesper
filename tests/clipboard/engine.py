"""Plays the Host for a clipboard test of a Client: talks straight to the engine's link.

  engine.py <socket>   on Linux, next to the engine

Reads commands from the input, one per line: "on", "off", "text <what to copy>",
"size <bytes>" (a long text). Prints every text that a device copied.
"""
import json
import socket
import sys
import threading
import time

link = socket.socket(socket.AF_UNIX)
link.connect(sys.argv[1])
wanted, streams, coming, queue, number = None, {}, {}, [], 0


def say(message):
    link.sendall(json.dumps(message).encode() + b"\n")


def listen():
    for line in link.makefile("rb"):
        message = json.loads(line)
        if message["type"] == "sample":
            told = message.get("clipboard")
            if told != streams.get(message["id"], "new"):
                print("stream", message["id"], "clipboard", told, flush=True)
            streams[message["id"]] = told
            if wanted is not None and told is not None and told != wanted:
                say({"type": "clipboard", "id": message["id"], "on": wanted})
            for part in queue[:8]:
                say({"type": "clip", "id": message["id"], "part": part})
            del queue[:8]
        elif message["type"] == "end":
            streams.pop(message.get("id"), None)
        elif message["type"] == "clip":
            part = bytes.fromhex(message["part"])
            total, offset = (int.from_bytes(part[i : i + 4], "big") for i in (4, 8))
            text = coming[0] + part[12:] if offset else part[12:]
            assert offset == 0 or len(coming[0]) == offset, "a part is missing"
            coming[0] = text
            if len(text) == total:
                text = text.decode()
                print("got", total, "bytes:", repr(text[:60]), flush=True)


threading.Thread(target=listen, daemon=True).start()
for line in sys.stdin:
    word, _, rest = line.strip().partition(" ")
    if word in ("on", "off"):
        wanted = word == "on"
    elif word in ("text", "size"):
        data = rest.replace("\\n", "\n").encode() if word == "text" else ("é🌙\n" * 9999).encode()[: int(rest) // 7 * 7]
        number += 1
        for at in range(0, len(data), 1000):
            header = b"".join(n.to_bytes(4, "big") for n in (number, len(data), at))
            queue.append((header + data[at : at + 1000]).hex())
    elif word == "wait":
        time.sleep(float(rest))
