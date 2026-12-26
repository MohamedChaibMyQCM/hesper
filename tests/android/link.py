"""A link between the emulated phone and the test PC that can be cut and restored.

    python3 link.py PC_ADDRESS BASE_PORT SWITCH_FILE

The link is down while SWITCH_FILE contains "down". Data waits a moment before a
connection closes, because the Android emulator loses the last byte otherwise.
"""
import asyncio
import pathlib
import socket
import sys

PC, BASE, SWITCH = sys.argv[1], int(sys.argv[2]), pathlib.Path(sys.argv[3])
TCP = [BASE - 5, BASE, BASE + 21]
UDP = [BASE + 9, BASE + 10, BASE + 11]
up = True
open_writers = set()


async def watch():
    global up
    while True:
        now = not (SWITCH.exists() and SWITCH.read_text().strip() == "down")
        if now != up:
            up = now
            print("link", "up" if up else "down", flush=True)
            if not up:
                for writer in list(open_writers):
                    writer.transport.abort()
        await asyncio.sleep(0.05)


async def copy(reader, writer):
    try:
        while data := await reader.read(65536):
            writer.write(data)
            await writer.drain()
        await asyncio.sleep(0.3)
        writer.write_eof()
    except (OSError, asyncio.CancelledError):
        writer.transport.abort()  # Broken on one side: say so on the other.


async def tcp(reader, writer, port):
    if not up:
        writer.transport.abort()
        return
    try:
        pc_reader, pc_writer = await asyncio.open_connection(PC, port)
    except OSError:
        writer.transport.abort()
        return
    open_writers.update((writer, pc_writer))
    await asyncio.gather(copy(reader, pc_writer), copy(pc_reader, writer))
    for w in (writer, pc_writer):
        open_writers.discard(w)
        w.close()


class ToPhone(asyncio.DatagramProtocol):
    def __init__(self, front, phone):
        self.front, self.phone = front, phone

    def datagram_received(self, data, _):
        if up:
            self.front.sendto(data, self.phone)


class FromPhone(asyncio.DatagramProtocol):
    def __init__(self, port):
        self.port, self.backs = port, {}

    def connection_made(self, transport):
        self.transport = transport

    def datagram_received(self, data, phone):
        if not up:
            return
        if phone not in self.backs:
            back = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            back.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4 << 20)
            back.setblocking(False)
            back.connect((PC, self.port))
            self.backs[phone] = back
            asyncio.ensure_future(asyncio.get_running_loop().create_datagram_endpoint(
                lambda: ToPhone(self.transport, phone), sock=back))
        try:
            self.backs[phone].send(data)
        except OSError:
            pass


async def main():
    loop = asyncio.get_running_loop()
    for port in TCP:
        await asyncio.start_server(lambda r, w, p=port: tcp(r, w, p), "0.0.0.0", port)
    for port in UDP:
        await loop.create_datagram_endpoint(lambda p=port: FromPhone(p), local_addr=("0.0.0.0", port))
    print("ready", flush=True)
    await watch()


asyncio.run(main())
