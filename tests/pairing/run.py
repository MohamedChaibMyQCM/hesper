"""Pair, refuse and remove devices through Hesper's page, with the real engine
and Host. Needs no screen. Nothing installed is touched.

python tests/pairing/run.py <engine folder> <hesper-host.exe> [--serve]

Needs `pip install cryptography`. The engine runs from a temporary folder, on
other ports, and only on 127.0.0.1. --serve keeps both running, without the
checks, so that a real app can be paired by hand.
"""
import argparse, datetime, hashlib, http.client, json, os, re, secrets, shutil, socket, ssl
import subprocess, sys, tempfile, threading, time, urllib.parse, uuid
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding, rsa
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

ENGINE, BASE, HOST_PORT = "127.0.0.1", 41989, 47800


class Device:
    """The pairing steps of a Moonlight client."""

    def __init__(self, folder, name):
        self.name, self.id = name, secrets.token_hex(8)
        self.key = rsa.generate_private_key(65537, 2048)
        who = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, "NVIDIA GameStream Client")])
        now = datetime.datetime.now(datetime.timezone.utc)
        self.cert = (x509.CertificateBuilder().subject_name(who).issuer_name(who).public_key(self.key.public_key())
                     .serial_number(1).not_valid_before(now - datetime.timedelta(1)).not_valid_after(now + datetime.timedelta(9))
                     .sign(self.key, hashes.SHA256()))
        self.pem = self.cert.public_bytes(serialization.Encoding.PEM)
        self.files = folder / f"{self.id}.pem", folder / f"{self.id}.key"
        self.files[0].write_bytes(self.pem)
        self.files[1].write_bytes(self.key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8,
                                                         serialization.NoEncryption()))
        self.result = None

    def ask(self, tls=False, path="pair", **fields):
        query = urllib.parse.urlencode({"uniqueid": self.id, "uuid": uuid.uuid4().hex, **fields})
        if tls:
            context = ssl.create_default_context()
            context.check_hostname, context.verify_mode = False, ssl.CERT_NONE  # Our own engine, on this PC.
            context.load_cert_chain(*self.files)
            c = http.client.HTTPSConnection(ENGINE, BASE - 5, context=context, timeout=30)
        else:
            c = http.client.HTTPConnection(ENGINE, BASE, timeout=60)
        c.request("GET", f"/{path}?{query}")
        return c.getresponse().read().decode()

    def step(self, **fields):
        reply = self.ask(devicename=self.name, updateState=1, **fields)
        if "<paired>1</paired>" not in reply:
            raise ConnectionError("The engine refused this step")
        return lambda tag: bytes.fromhex(re.search(rf"<{tag}>(.*?)</{tag}>", reply)[1])

    def pair(self, pin):
        salt = secrets.token_bytes(16)
        cipher = Cipher(algorithms.AES(hashlib.sha256(salt + pin.encode()).digest()[:16]), modes.ECB())
        encrypt, decrypt = (lambda d: cipher.encryptor().update(d)), (lambda d: cipher.decryptor().update(d))
        # Waits here until someone types the number on Hesper's page.
        self.step(phrase="getservercert", salt=salt.hex(), clientcert=self.pem.hex())
        reply = self.step(clientchallenge=encrypt(secrets.token_bytes(16)).hex())
        challenge = decrypt(reply("challengeresponse"))[32:48]
        secret = secrets.token_bytes(16)
        proof = hashlib.sha256(challenge + self.cert.signature + secret).digest()
        self.step(serverchallengeresp=encrypt(proof).hex())
        self.step(clientpairingsecret=(secret + self.key.sign(secret, padding.PKCS1v15(), hashes.SHA256())).hex())
        self.ask(tls=True, devicename=self.name, updateState=1, phrase="pairchallenge")

    def start(self, pin):
        def work():
            try:
                self.pair(pin)
                self.result = True
            except (ConnectionError, OSError, http.client.HTTPException):
                self.result = False
        self.thread = threading.Thread(target=work, daemon=True)
        self.thread.start()

    def is_let_in(self):
        try:
            return 'status_code="200"' in self.ask(tls=True, path="applist")
        except (OSError, http.client.HTTPException):
            return False


def wait(what, look, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        if found := look():
            print(f"ok   {what}")
            return found
        time.sleep(0.1)
    sys.exit(f"FAIL {what}")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("engine", type=Path)
    ask.add_argument("host", type=Path)
    ask.add_argument("--serve", action="store_true")
    a = ask.parse_args()
    with socket.socket() as probe:
        if probe.connect_ex(("127.0.0.1", HOST_PORT)) == 0:
            sys.exit("Hesper is running on this PC. Quit it and stop its engine first: the test needs their places.")
    work = Path(tempfile.mkdtemp(prefix="hesper-pairing-"))
    running = []
    out = open(work / "engine.out", "w")
    try:
        # More paired devices, with longer names, than fit on one line of the link.
        old = [] if a.serve else [{"name": "\x01" * 128, "cert": Device(work, "old").pem.decode(), "uuid": str(uuid.uuid4()),
                                   "enabled": "true"} for _ in range(60)]
        (work / "state.json").write_text(json.dumps({"root": {"uniqueid": str(uuid.uuid4()), "named_devices": old}}))
        (work / "apps.json").write_text(json.dumps({"env": {}, "apps": [{"name": "Desktop"}]}))
        w = work.as_posix()
        (work / "engine.conf").write_text(
            f"port = {BASE}\nbind_address = {ENGINE}\nfile_state = {w}/state.json\nfile_apps = {w}/apps.json\n"
            f"log_path = {w}/engine.log\npkey = {w}/server.key\ncert = {w}/server.pem\nmin_log_level = debug\n"
            "stream_audio = disabled\ninstall_steam_audio_drivers = disabled\nsystem_tray = disabled\nupnp = disabled\n")
        running.append(subprocess.Popen([a.engine / "sunshine.exe", work / "engine.conf"], cwd=a.engine, stdout=out, stderr=out))
        env = {**os.environ, "LOCALAPPDATA": str(work), "HESPER_TEST_ENGINE": "1"}  # Keep the test out of the real history.
        host = subprocess.Popen([a.host, "--no-open"], stdout=subprocess.PIPE, text=True, env=env)
        running.append(host)
        host.stdout.readline()
        page = host.stdout.readline().strip()

        def hesper(path, body=None):
            c = http.client.HTTPConnection("127.0.0.1", HOST_PORT, timeout=5)
            c.request("POST" if body else "GET", path, body and json.dumps(body), {"Authorization": "Bearer " + page.split("#")[1]})
            reply = c.getresponse()
            return reply.status, json.loads(reply.read())

        def devices():
            return hesper("/api/state")[1]["devices"]

        def say(**body):
            return hesper("/api/devices", body)[0] == 200

        def answer():
            now = devices()
            return not now["asked"] and now["answer"]

        def open_port():
            try:
                return socket.create_connection((ENGINE, BASE), 1).close() is None
            except OSError:
                return False

        wait("the engine answers", open_port, 60)
        wait("the Host has the engine's list of devices", lambda: devices()["paired"] is not None, 20)
        if a.serve:
            print(page, flush=True)
            while True:
                time.sleep(1)
        assert 0 < len(devices()["paired"]) < 60, "a long list is cut, and the link survives"

        phone = Device(work, "Pixel 9")
        phone.start("0412")
        found = wait("a waiting device is shown", lambda: devices()["waiting"])[0]
        assert found["name"] == "Pixel 9" and found["address"] == ENGINE, found
        assert not phone.is_let_in(), "not before it is accepted"
        assert say(do="pair", id=found["id"], pin="9999", name="Phone")
        said = wait("a wrong number is refused", answer)
        phone.thread.join(15)
        assert not said["ok"] and "wrong" in said["what"] and phone.result is False and not phone.is_let_in(), said

        phone = Device(work, "roth")
        phone.start("0412")
        found = wait("it can try again", lambda: devices()["waiting"])[0]
        assert say(do="pair", id=found["id"], pin="0412", name="Téléphone")
        said = wait("the right number is accepted", answer)
        phone.thread.join(15)
        assert said["ok"] and phone.result, said
        wait("the device is let in", phone.is_let_in)
        assert not devices()["waiting"]

        def offered():
            return re.findall(r"<AppTitle>(.*?)</AppTitle>", phone.ask(tls=True, path="applist"))

        def apps():
            return hesper("/api/state")[1]["apps"]

        def about_app(**body):
            return hesper("/api/apps", body)

        def settled():
            return not apps()["busy"]

        assert offered() == ["Desktop"] and apps()["list"] == [{"name": "Desktop", "desktop": True}], apps()
        started = time.time()
        programs = hesper("/api/programs")[1]
        print(f"ok   {len(programs)} programs found in {time.time() - started:.1f} s")
        for program in programs[:3]:
            assert about_app(do="allow", path=program["path"])[0] == 200
            wait(f"an app is allowed", settled)
        names = [p["name"] for p in programs[:3]]
        assert offered() == ["Desktop", *names], (offered(), names)
        wait("the page shows it", lambda: [a["name"] for a in apps()["list"]] == ["Desktop", *names])
        about_app(do="allow", path=programs[0]["path"])
        wait("the same app twice is refused", lambda: apps()["problem"] and "already" in apps()["problem"])
        assert about_app(do="allow", path="C:\\Windows\\System32\\cmd.exe /c calc")[0] == 400
        assert about_app(do="remove", name="Desktop")[0] == 400
        assert offered() == ["Desktop", *names]
        for name in names:
            assert about_app(do="remove", name=name)[0] == 200
            wait("an app is removed", settled)
        assert offered() == ["Desktop"], offered()
        kinds = [e["kind"] for e in hesper("/api/state")[1]["events"]]
        assert kinds.count("app-allowed") == 3 and kinds.count("app-removed") == 3, kinds
        assert not list(work.glob("*.hesper")), "nothing half-written is left"

        stranger = Device(work, "\x07<b>" + "x" * 5000)
        stranger.start("1111")
        found = wait("a strange name does no harm", lambda: devices()["waiting"])[0]
        assert len(found["name"]) <= 40 and "\x07" not in found["name"], found
        assert say(do="refuse", id=found["id"])
        assert wait("a device can be refused", answer)["ok"]
        stranger.thread.join(15)
        assert stranger.result is False and not stranger.is_let_in()

        mine = json.loads((work / "state.json").read_text(encoding="utf8"))["root"]["named_devices"][-1]
        assert mine["name"] == "Téléphone", mine["name"]
        assert devices()["paired"][0] == {"id": mine["uuid"], "name": "Téléphone"}, "the newest is first"
        assert say(do="forget", id=mine["uuid"])
        assert wait("a device can be removed", answer)["ok"]
        wait("a removed device is no longer let in", lambda: not phone.is_let_in())

        log = "".join(f.read_text(errors="replace") for f in (work / "engine.log", work / "engine.out") if f.exists())
        assert log, "there is a log to look at"
        print("ok   the number is not in the engine's log" if not re.search(r"\b0412\b", log)
              else "NOTE the number is in the engine's debug log")
    finally:
        for p in reversed(running):
            p.kill()
            p.wait()
        out.close()
        shutil.rmtree(work, ignore_errors=True)


main()
