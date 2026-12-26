"""Watch the virtual controller like a game on Linux does. Started by run.py --pad.

Counts how often each button was pressed and let go, notes the ends that the
sticks and triggers reached, and makes the controller rumble once. Prints the
result when its input closes.
"""
import fcntl, glob, json, os, select, struct, sys, time

EVENT = struct.Struct("llHHi")
KEY, ABS, FF, RUMBLE = 1, 3, 0x15, 0x50
SET_EFFECT = 0x40304580  # EVIOCSFF


def find():
    for name in glob.glob("/sys/class/input/event*/device/name"):
        if "Sunshine" in (text := open(name).read().strip()) and os.path.exists(os.path.dirname(name) + "/capabilities/ff") \
                and open(os.path.dirname(name) + "/capabilities/ff").read().strip("0 \n"):
            return "/dev/input/" + name.split("/")[4], text
    return None


presses, ends, name, started, rumbled = {}, {}, None, None, False
device = None
while True:
    ready, _, _ = select.select([sys.stdin, *([device] if device is not None else [])], [], [], 0.2)
    if sys.stdin in ready and not sys.stdin.read(1):
        break
    if device is None:
        if found := find():
            path, name = found
            device, started = os.open(path, os.O_RDWR), time.time()
        continue
    if not rumbled and time.time() - started > 4:
        rumbled = True
        effect = bytearray(struct.pack("HhHHHHH2xHH", RUMBLE, -1, 0, 0, 0, 500, 0, 0xC000, 0x4000).ljust(48, b"\0"))
        fcntl.ioctl(device, SET_EFFECT, effect)
        os.write(device, EVENT.pack(0, 0, FF, struct.unpack_from("h", effect, 2)[0], 1))
    if device in ready:
        try:
            data = os.read(device, EVENT.size * 64)
        except OSError:  # The controller was unplugged.
            break
        for _, _, kind, code, value in EVENT.iter_unpack(data):
            if kind == KEY:
                presses.setdefault(str(code), [0, 0])[1 - value] += 1
            elif kind == ABS:
                low, high = ends.get(str(code), (0, 0))
                ends[str(code)] = (min(low, value), max(high, value))
print(json.dumps({"name": name, "buttons": presses, "ends": ends}), flush=True)
