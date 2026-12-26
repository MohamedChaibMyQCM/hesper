"""Stream this PC to itself through a connection that gets worse, with the real
engine, encoder, protocol and Host. Nothing installed is touched.

python tests/stream/run.py <engine folder> <client.exe> <hesper-host.exe> [--fixed]

The engine runs from a temporary folder, on other ports, and only on 127.0.0.1.
A window with a moving picture opens for the length of the test. --fixed keeps
the bitrate constant, for comparison. --smooth never lowers the frame rate.

Without a screen, --wsl <distribution> uses an engine built for Linux instead,
on a virtual screen. Then <engine folder> is the engine program inside WSL, and
the example link_to_wsl must be built (cargo build --release --examples).

--two-screens (with --wsl) switches to a second screen and back in the good
part, and reads the received video to see that the picture really changed.

--queue 300 (with --wsl) lets the narrow point keep up to 300 ms of data
waiting, like a home router, before it drops anything.

--jumpy (with --wsl) makes replies come now early, now late, like mobile data.

--pad (with --wsl) plays with a controller all the time, also while the
connection is weak, and reads it in Linux like a game does.
"""
import argparse, ctypes, heapq, http.client, json, os, re, secrets, shutil, socket, ssl
import subprocess, sys, tempfile, threading, time, uuid
from pathlib import Path

LINK = "/tmp/hesper-engine.sock"  # Inside WSL.
ENGINE, PROXY, BASE = "127.0.0.1", "127.0.0.2", 40989
# A Host built with HESPER_TEST_PLACE=1 runs next to an installed Hesper. Needs --wsl.
HOST_PORT = 47810 if os.environ.get("HESPER_TEST_PLACE") else 47800
SECONDS, DELAY = 90, 0.030  # 30 ms each way
SLOW = 5_000
# What Linux calls the buttons that the client presses, without the four arrows.
BUTTONS = {"304": "A", "305": "B", "307": "X", "308": "Y", "310": "LB", "311": "RB", "315": "Start", "314": "Back", "317": "left stick", "318": "right stick", "316": "Guide"}
SWITCHES = {8: 1, 16: 0}  # Second of the stream: number of the screen.


def room(t):
    """What the connection carries, in kbps, t seconds into the stream."""
    return SLOW if 25 <= t < 60 else 40_000


class Link:
    """UDP between client and engine. What does not fit is dropped, like the
    mobile relay in our first real test; nothing is queued."""

    def __init__(self, ports):
        self.start = None
        self.credit, self.last = 0.0, time.perf_counter()
        self.sent = self.dropped = 0
        self.queue, self.order, self.wake = [], 0, threading.Condition()
        self.stop = False
        for port in ports:
            threading.Thread(target=self.front, args=(port,), daemon=True).start()
        threading.Thread(target=self.deliver, daemon=True).start()

    @staticmethod
    def socket():
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        for kind in (socket.SO_RCVBUF, socket.SO_SNDBUF):
            s.setsockopt(socket.SOL_SOCKET, kind, 8 << 20)
        return s

    def front(self, port):
        outside, inside = self.socket(), {}
        outside.bind((PROXY, port))
        while not self.stop:
            try:
                data, client = outside.recvfrom(65536)
            except OSError:
                continue  # Windows reports an earlier unreachable port here.
            if client not in inside:
                inside[client] = back = self.socket()
                back.bind((ENGINE, 0))
                threading.Thread(target=self.back, args=(back, outside, client), daemon=True).start()
            self.later(data, inside[client], (ENGINE, port))

    def back(self, back, outside, client):
        while not self.stop:
            try:
                data, _ = back.recvfrom(65536)
            except OSError:
                continue
            if self.fits(len(data) + 28):
                self.later(data, outside, client)

    def fits(self, size):
        now = time.perf_counter()
        with self.wake:
            rate = room(now - self.start if self.start else 0) * 125
            self.credit = min(self.credit + (now - self.last) * rate, rate * 0.05)
            self.last = now
            self.sent += 1
            if self.credit < size:
                self.dropped += 1
                return False
            self.credit -= size
            return True

    def later(self, data, sock, to):
        with self.wake:
            self.order += 1
            heapq.heappush(self.queue, (time.perf_counter() + DELAY, self.order, data, sock, to))
            self.wake.notify()

    def deliver(self):
        while not self.stop:
            with self.wake:
                while not self.queue:
                    self.wake.wait()
                wait = self.queue[0][0] - time.perf_counter()
                item = heapq.heappop(self.queue) if wait <= 0 else None
            if item:
                try:
                    item[3].sendto(item[2], item[4])
                except OSError:
                    pass
            else:
                time.sleep(min(wait, 0.001))


class LinuxLink:
    """The kernel in WSL does the same there."""

    def __init__(self, linux, script, queue):
        self.command, self.queue, self.start = [*linux, "bash", script, "room"], str(queue), None
        threading.Thread(target=self.follow, daemon=True).start()

    def follow(self):
        now = room(0)
        while True:
            wanted = room(time.perf_counter() - self.start) if self.start else now
            if wanted != now:
                now = wanted
                subprocess.run([*self.command, str(now), self.queue], check=True, stderr=subprocess.DEVNULL)
            time.sleep(0.05)


def forward_tcp(port):
    def pipe(a, b):
        try:
            while data := a.recv(65536):
                b.sendall(data)
            b.shutdown(socket.SHUT_WR)
        except OSError:
            pass

    server = socket.create_server((PROXY, port))
    while True:
        a, _ = server.accept()
        b = socket.create_connection((ENGINE, port))
        for pair in ((a, b), (b, a)):
            threading.Thread(target=pipe, args=pair, daemon=True).start()


def free_ports():
    """WSL can keep whole blocks of ports for itself, and netstat does not show them."""
    for base in range(BASE, 20000, -1000):
        try:
            for kind, steps in ((socket.SOCK_STREAM, (-5, 0, 1, 21)), (socket.SOCK_DGRAM, (9, 10, 11))):
                for step in steps:
                    with socket.socket(type=kind) as s:
                        s.bind(("0.0.0.0", base + step))
            return base
        except OSError:
            pass
    sys.exit("No free ports.")


def wake_screen():
    """Windows refuses to capture a screen that is switched off."""
    ctypes.windll.kernel32.SetThreadExecutionState(0x80000003)  # Stay on until this program ends.
    for step in (1, -1):
        ctypes.windll.user32.mouse_event(1, step, 0, 0, 0)
    time.sleep(3)


def green_seconds(video):
    """Seconds of the video that show the plain green screen, from its colours."""
    out = subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-r", "60", "-i", video, "-vf",
                          "scale=64:36,format=rgb24", "-f", "rawvideo", "-"], capture_output=True).stdout
    size, green = 64 * 36 * 3, []
    for at in range(0, len(out) - size + 1, size):
        middle = at + (18 * 64 + 32) * 3
        r, g, b = out[middle:middle + 3]
        flat = max(out[at + 1 + 3 * 64 * 10:at + size - 3 * 64 * 10:3]) - min(out[at + 1 + 3 * 64 * 10:at + size - 3 * 64 * 10:3]) < 12
        green.append(flat and g > 120 and r < 60 and b < 60)
    parts, start = [], None
    for i, on in enumerate(green + [False]):
        if on and start is None:
            start = i
        elif not on and start is not None:
            parts.append((round(start / 60, 1), round(i / 60, 1)))
            start = None
    return [p for p in parts if p[1] - p[0] > 0.5], round(len(green) / 60, 1)


def judge_pad(seen, told):
    """Whether everything that the client did arrived, and the rumble came back."""
    rounds = int(re.search(r"rounds (\d+)", told)[1])
    lost = {name: seen["buttons"].get(code) for code, name in BUTTONS.items() if seen["buttons"].get(code) != [rounds, rounds]}
    # Axes 0 to 5: left stick, left trigger, right stick, right trigger. 16 and 17: the arrows.
    short = [code for code in ("0", "1", "3", "4") if not (seen["ends"].get(code, (0, 0))[0] <= -32767 and seen["ends"][code][1] >= 32767)]
    short += [code for code in ("2", "5") if seen["ends"].get(code, (0, 0))[1] < 255]
    short += [code for code in ("16", "17") if seen["ends"].get(code) != [-1, 1]]
    rumbles = re.findall(r"rumble \d+ (\d+) (\d+)", told)
    print(f"Controller: {seen['name']}, {rounds} rounds. Wrong buttons: {lost or 'none'}. Wrong axes: {short or 'none'}. Rumble at the client: {rumbles}")


def tag(xml, name):
    found = re.search(rf"<{name}>(.*?)</{name}>", xml)
    if not found:
        sys.exit(f"The engine did not answer with {name}: {xml}")
    return found[1]


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("engine")
    ask.add_argument("client", type=Path)
    ask.add_argument("host", type=Path)
    ask.add_argument("--fixed", action="store_true")
    ask.add_argument("--smooth", action="store_true")
    ask.add_argument("--wsl")
    ask.add_argument("--plain", action="store_true", help="act like a Client that can't show another size")
    ask.add_argument("--save", type=Path, help="write the video as it arrived")
    ask.add_argument("--slow", type=int, default=5_000, help="kbps while the connection is slow")
    ask.add_argument("--kbps", type=int, default=20_000)
    ask.add_argument("--keep", type=Path, help="copy the engine log here")
    ask.add_argument("--fps", type=int, default=60)
    ask.add_argument("--two-screens", action="store_true")
    ask.add_argument("--window", action="store_true", help="show the moving picture in a corner, not over the whole screen")
    ask.add_argument("--pad", action="store_true")
    ask.add_argument("--queue", type=int, default=8)
    ask.add_argument("--jumpy", action="store_true")
    ask.add_argument("--alone", action="store_true", help="no Hesper Host, as before anyone signs in")
    a = ask.parse_args()
    with socket.socket() as probe:
        if not a.alone and probe.connect_ex(("127.0.0.1", HOST_PORT)) == 0:
            sys.exit("Hesper is running on this PC. Quit it and stop its engine first: the test needs their places.")
    if (a.two_screens or a.pad or a.alone or a.jumpy or a.queue != 8) and not a.wsl:
        sys.exit("--two-screens, --pad, --alone, --jumpy and --queue need --wsl.")
    if a.alone and (a.two_screens or a.fixed or a.smooth):
        sys.exit("--two-screens, --fixed and --smooth need the Host.")
    global SLOW
    SLOW = a.slow
    work = Path(tempfile.mkdtemp(prefix="hesper-stream-"))
    running = []
    if not a.wsl:
        global BASE
        BASE = free_ports()
    if a.two_screens and not a.save:
        a.save = work / "video"
    if not a.wsl:
        wake_screen()
    if not a.wsl and "No screen is on" in subprocess.run([a.host, "doctor"], capture_output=True, text=True).stdout:
        work.rmdir()
        sys.exit("No screen is on. Open the laptop lid and unlock Windows, then run this again.")
    engine_out = open(work / "engine.out", "w")
    try:
        cert, key = work / "client.pem", work / "client.key"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=test",
                        "-keyout", key, "-out", cert], check=True, capture_output=True, env={**os.environ, "MSYS_NO_PATHCONV": "1"})
        # The test client is paired in this temporary engine only.
        (work / "state.json").write_text(json.dumps({"root": {"uniqueid": str(uuid.uuid4()), "named_devices": [
            {"name": "test", "cert": cert.read_text(), "uuid": str(uuid.uuid4()), "enabled": "true"}]}}))
        (work / "apps.json").write_text(json.dumps({"env": {}, "apps": [{"name": "Desktop"}]}))
        w = work.as_posix()
        if a.wsl:
            w = f"/mnt/{w[0].lower()}{w[2:]}"
        (work / "engine.conf").write_text(
            f"port = {BASE}\nfile_state = {w}/state.json\nfile_apps = {w}/apps.json\n"
            f"log_path = {w}/engine.log\npkey = {w}/server.key\ncert = {w}/server.pem\nmin_log_level = debug\n"
            "stream_audio = disabled\ninstall_steam_audio_drivers = disabled\nsystem_tray = disabled\nupnp = disabled\n"
            + ("capture = x11\nencoder = software\n" if a.wsl else f"bind_address = {ENGINE}\n"))
        if a.wsl:
            script = Path(__file__).with_name("linux-engine.sh").resolve().as_posix()
            script = f"/mnt/{script[0].lower()}{script[2:]}"
            linux = ["wsl.exe", "-d", a.wsl, "-u", "root", "--"]
            running.append(subprocess.Popen(
                [*linux, "bash", script, a.engine, f"{w}/engine.conf", LINK, str(BASE), "two" if a.two_screens else "one", str(a.fps), "jumpy" if a.jumpy else "steady"],
                stdin=subprocess.PIPE, stdout=engine_out, stderr=engine_out))
        else:
            running.append(subprocess.Popen([Path(a.engine) / "sunshine.exe", work / "engine.conf"], cwd=a.engine,
                                            stdout=engine_out, stderr=engine_out))
        for port in range(100):
            try:
                early = http.client.HTTPConnection(ENGINE, BASE, timeout=2)
                early.request("GET", "/serverinfo")
                early.getresponse().read()
                early.close()
                break
            except (OSError, http.client.HTTPException):
                time.sleep(0.3)

        if not a.alone:
            if a.wsl:
                running.append(subprocess.Popen([a.host.parent / "examples" / "link_to_wsl.exe", a.wsl, LINK],
                                                stdout=subprocess.DEVNULL, stderr=engine_out))
            env = {**os.environ, "LOCALAPPDATA": str(work), "HESPER_TEST_ENGINE": "1"}  # Keep the test out of the real history.
            host = subprocess.Popen([a.host, "--no-open"], stdout=subprocess.PIPE, text=True, env=env)
            running.append(host)
            host.stdout.readline()
            token = host.stdout.readline().split("#")[1].strip()

        def hesper(method, path, body=None):
            if a.alone:
                return {"streams": [], "sessions": []}
            c = http.client.HTTPConnection("127.0.0.1", HOST_PORT, timeout=5)
            c.request(method, path, body and json.dumps(body), {"Authorization": f"Bearer {token}"})
            return json.loads(c.getresponse().read())

        if not a.alone:
            hesper("PUT", "/api/settings", {"adaptive": not a.fixed, "adapt_frames": not a.smooth, "limit_kbps": 0})
            for _ in range(20):
                if hesper("GET", "/api/state")["engine"]:
                    break
                time.sleep(0.5)
            else:
                sys.exit("The Host did not find the engine.")

        tls = ssl.create_default_context()
        tls.check_hostname, tls.verify_mode = False, ssl.CERT_NONE  # Our own engine, on this PC.
        tls.load_cert_chain(cert, key)

        def engine(path):
            c = http.client.HTTPSConnection(ENGINE, BASE - 5, context=tls, timeout=60)
            try:
                c.request("GET", path, headers={"Connection": "close"})
                return c.getresponse().read().decode()
            finally:
                c.close()

        if fatal := re.search(r"Fatal: .*", (work / "engine.log").read_text(errors="replace")):
            sys.exit(f"The engine did not start: {fatal[0]}")
        who = "uniqueid=0123456789ABCDEF&uuid=" + uuid.uuid4().hex
        info = engine(f"/serverinfo?{who}")
        app = re.search(r"<ID>(\d+)</ID>", engine(f"/applist?{who}"))[1]

        # Hard to compress, so the bitrate really matters.
        a.wsl or running.append(subprocess.Popen(
            ["ffplay", "-hide_banner", "-loglevel", "error", "-an",
             *(["-noborder", "-left", "40", "-top", "40", "-x", "1000", "-y", "625"] if a.window else ["-fs"]), "-f", "lavfi",
             "-i", f"testsrc2=s=640x400:r={a.fps},noise=alls=30:allf=t,scale=2560:1600:flags=neighbor"],
            stdin=subprocess.DEVNULL))
        time.sleep(2)

        secret, number = secrets.token_hex(16), secrets.randbelow(2**31)
        launched = engine(f"/launch?{who}&appid={app}&mode=1920x1080x{a.fps}&additionalStates=1&sops=0&rikey={secret}"
                          f"&rikeyid={number}&localAudioPlayMode=1&surroundAudioInfo=196610&corever=1{"" if a.plain else "&hesperResize=1"}")
        url = tag(launched, "sessionUrl0")
        if a.wsl:
            link, front = LinuxLink(linux, script, a.queue), ENGINE
        else:
            link, front = Link([BASE + 9, BASE + 10, BASE + 11]), PROXY
            threading.Thread(target=forward_tcp, args=(BASE + 21,), daemon=True).start()
        client = subprocess.Popen([a.client, front, re.sub(r"//[^:/]+", f"//{front}", url), tag(info, "appversion"),
                                   tag(info, "ServerCodecModeSupport"), secret, str(number), str(a.kbps), str(SECONDS), *([a.save] if a.save else [])],
                                  stdout=subprocess.PIPE, text=True, env={**os.environ, "HESPER_FPS": str(a.fps), **({"HESPER_PAD": str(work / "pad.txt")} if a.pad else {})})
        running.append(client)
        if a.pad:
            game = subprocess.Popen([*linux, "python3", script.replace("linux-engine.sh", "pad.py")], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
            running.append(game)
        print("second  room  target  sent picture lines  fps | frames  missing  arrived  delay | delay at the Host, path, state")
        rows = []
        for line in client.stdout:
            s, frames, missing, kbps, delay = map(int, line.split())
            if s == 1:
                link.start = time.perf_counter() - 1
            state = hesper("GET", "/api/state")
            streams = state["streams"]
            if a.two_screens and s in SWITCHES:
                print("Screens:", state["screens"], "now asking for number", SWITCHES[s],
                      hesper("POST", "/api/screen", {"name": state["screens"]["names"][SWITCHES[s]]}))
            seen = streams[-1] if streams else None
            live = seen["live"] if seen else {"target_kbps": 0, "sent_kbps": 0, "rtt_ms": 0}
            rows.append((s, frames, missing))
            print(f"{s:6} {room(s):5} {live['target_kbps']:7} {live['sent_kbps']:5} {live.get('picture_kbps', 0):6} {seen['now_height'] if seen else 0:5} {seen['now_fps'] if seen else 0:4} | {frames:6} {missing:8} {kbps:8} {delay:6} | "
                  + (f"{live['rtt_ms']} ms, {seen['path']}, {seen['state']}, {seen['codec']}, adjustable={seen['adjustable']}" if seen else "not seen by the Host"), flush=True)
        for name, first, last in (("good", 5, 25), ("slow, first 3 s", 26, 28), ("slow, after that", 29, 60), ("good again", 63, SECONDS)):
            part = [r for r in rows if first <= r[0] <= last]
            got, lost = sum(r[1] for r in part), sum(r[2] for r in part)
            if part:
                print(f"{name:17} {got / len(part):5.1f} fps, {100 * lost / max(got + lost, 1):5.1f}% of frames missing")
        client.wait(10)
        if a.pad:
            judge_pad(json.loads(game.communicate(timeout=10)[0]), (work / "pad.txt").read_text())
        if a.two_screens:
            parts, length = green_seconds(a.save)
            print(f"Second screen seen from/to second: {parts} of {length}")
        time.sleep(4)
        print("Saved session:", hesper("GET", "/api/state")["sessions"][:1])
    finally:
        for p in reversed(running):
            if p.stdin:  # Tells linux-engine.sh to stop its own programs first.
                p.stdin.close()
                time.sleep(2)
            p.kill()
            p.wait()
        engine_out.close()
        if a.keep:
            engine_log = work / "engine.log"
            shutil.copy(engine_log if engine_log.exists() else work / "engine.out", a.keep)
        shutil.rmtree(work, ignore_errors=True)


main()
