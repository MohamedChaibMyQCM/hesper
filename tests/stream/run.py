"""Stream this PC to itself through a connection that gets worse, with the real
engine, encoder, protocol and Host. Nothing installed is touched.

python tests/stream/run.py <engine folder> <client.exe> <hesper-host.exe> [--fixed]

The engine runs from a temporary folder, on other ports, and only on 127.0.0.1.
A window with a moving picture opens for the length of the test. --fixed keeps
the bitrate constant, for comparison.
"""
import argparse, ctypes, heapq, http.client, json, os, re, secrets, shutil, socket, ssl
import subprocess, sys, tempfile, threading, time, uuid
from pathlib import Path

ENGINE, PROXY, BASE, HOST_PORT = "127.0.0.1", "127.0.0.2", 40989, 47800
SECONDS, DELAY = 90, 0.030  # 30 ms each way


def room(t):
    """What the connection carries, in kbps, t seconds into the stream."""
    return 5_000 if 25 <= t < 60 else 40_000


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


def wake_screen():
    """Windows refuses to capture a screen that is switched off."""
    ctypes.windll.kernel32.SetThreadExecutionState(0x80000003)  # Stay on until this program ends.
    for step in (1, -1):
        ctypes.windll.user32.mouse_event(1, step, 0, 0, 0)
    time.sleep(3)


def tag(xml, name):
    found = re.search(rf"<{name}>(.*?)</{name}>", xml)
    if not found:
        sys.exit(f"The engine did not answer with {name}: {xml}")
    return found[1]


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("engine", type=Path)
    ask.add_argument("client", type=Path)
    ask.add_argument("host", type=Path)
    ask.add_argument("--fixed", action="store_true")
    ask.add_argument("--kbps", type=int, default=20_000)
    ask.add_argument("--keep", type=Path, help="copy the engine log here")
    a = ask.parse_args()
    work = Path(tempfile.mkdtemp(prefix="hesper-stream-"))
    running = []
    wake_screen()
    if "No screen is on" in subprocess.run([a.host, "doctor"], capture_output=True, text=True).stdout:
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
        (work / "engine.conf").write_text(
            f"port = {BASE}\nbind_address = {ENGINE}\nfile_state = {w}/state.json\nfile_apps = {w}/apps.json\n"
            f"log_path = {w}/engine.log\npkey = {w}/server.key\ncert = {w}/server.pem\nmin_log_level = debug\n"
            "stream_audio = disabled\ninstall_steam_audio_drivers = disabled\nsystem_tray = disabled\nupnp = disabled\n")
        running.append(subprocess.Popen([a.engine / "sunshine.exe", work / "engine.conf"], cwd=a.engine,
                                        stdout=engine_out, stderr=engine_out))
        for port in range(100):
            try:
                socket.create_connection((ENGINE, BASE - 5), 1).close()
                break
            except OSError:
                time.sleep(0.3)

        env = {**os.environ, "LOCALAPPDATA": str(work)}  # Keep the test out of the real history.
        host = subprocess.Popen([a.host, "--no-open"], stdout=subprocess.PIPE, text=True, env=env)
        running.append(host)
        host.stdout.readline()
        token = host.stdout.readline().split("#")[1].strip()

        def hesper(method, path, body=None):
            c = http.client.HTTPConnection("127.0.0.1", HOST_PORT, timeout=5)
            c.request(method, path, body and json.dumps(body), {"Authorization": f"Bearer {token}"})
            return json.loads(c.getresponse().read())

        hesper("PUT", "/api/settings", {"adaptive": not a.fixed, "limit_kbps": 0})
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
            c.request("GET", path)
            return c.getresponse().read().decode()

        who = "uniqueid=0123456789ABCDEF&uuid=" + uuid.uuid4().hex
        info = engine(f"/serverinfo?{who}")
        app = re.search(r"<ID>(\d+)</ID>", engine(f"/applist?{who}"))[1]

        # Hard to compress, so the bitrate really matters.
        running.append(subprocess.Popen(
            ["ffplay", "-hide_banner", "-loglevel", "error", "-fs", "-an", "-f", "lavfi",
             "-i", "life=s=1280x800:mold=10:r=60:ratio=0.3:death_color=#C83232:life_color=#00ff00,scale=2560:1600:flags=neighbor"],
            stdin=subprocess.DEVNULL))
        time.sleep(2)

        secret, number = secrets.token_hex(16), secrets.randbelow(2**31)
        launched = engine(f"/launch?{who}&appid={app}&mode=1920x1080x60&additionalStates=1&sops=0&rikey={secret}"
                          f"&rikeyid={number}&localAudioPlayMode=1&surroundAudioInfo=196610&corever=1")
        url = tag(launched, "sessionUrl0")
        link = Link([BASE + 9, BASE + 10, BASE + 11])
        threading.Thread(target=forward_tcp, args=(BASE + 21,), daemon=True).start()
        client = subprocess.Popen([a.client, PROXY, url.replace(ENGINE, PROXY), tag(info, "appversion"),
                                   tag(info, "ServerCodecModeSupport"), secret, str(number), str(a.kbps), str(SECONDS)],
                                  stdout=subprocess.PIPE, text=True)
        running.append(client)
        print("second  room  target  sent | frames  missing  arrived  delay | path, state")
        rows = []
        for line in client.stdout:
            s, frames, missing, kbps, delay = map(int, line.split())
            if s == 1:
                link.start = time.perf_counter() - 1
            streams = hesper("GET", "/api/state")["streams"]
            seen = streams[-1] if streams else None
            live = seen["live"] if seen else {"target_kbps": 0, "sent_kbps": 0}
            rows.append((s, frames, missing))
            print(f"{s:6} {room(s):5} {live['target_kbps']:7} {live['sent_kbps']:5} | {frames:6} {missing:8} {kbps:8} {delay:6} | "
                  + (f"{seen['path']}, {seen['state']}, {seen['codec']}, adjustable={seen['adjustable']}" if seen else "not seen by the Host"), flush=True)
        for name, first, last in (("good", 5, 25), ("slow, first 3 s", 26, 28), ("slow, after that", 29, 60), ("good again", 63, SECONDS)):
            part = [r for r in rows if first <= r[0] <= last]
            got, lost = sum(r[1] for r in part), sum(r[2] for r in part)
            if part:
                print(f"{name:17} {got / len(part):5.1f} fps, {100 * lost / max(got + lost, 1):5.1f}% of frames missing")
        client.wait(10)
        time.sleep(4)
        print("Saved session:", hesper("GET", "/api/state")["sessions"][:1])
    finally:
        for p in reversed(running):
            p.kill()
            p.wait()
        engine_out.close()
        if a.keep:
            engine_log = work / "engine.log"
            shutil.copy(engine_log if engine_log.exists() else work / "engine.out", a.keep)
        shutil.rmtree(work, ignore_errors=True)


main()
