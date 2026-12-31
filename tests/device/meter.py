#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""The energy meter of MANUAL.md. It shares no line with stationowl and behaves like the devices that
are met on site, not like the one that a programmer would wish for. The options make it worse.

  python3 tests/device/meter.py [--port 0]      prints its address; DISPLAY is what it shows
"""

import argparse
import socket
import struct
import threading
import time

DISPLAY = {
    "U1": 231.4, "U2": 229.8, "U3": 230.6, "I1": 12.5, "I2": 11.75, "I3": 13.02, "F": 50.02,
    "P": -8432, "E": 81_234_567_890, "T": 41.5, "TX": None, "S": 0b100, "MODE": 1,
}


def low_first(kind, value):
    words = struct.unpack(f">{struct.calcsize(kind) // 2}H", struct.pack(">" + kind, value))
    return list(reversed(words))


def registers(show, sensor):
    """By function, then by the number on the wire."""
    volts = [round(show[u] * 10) for u in ("U1", "U2", "U3")]
    amperes = [round(show[i] * 100) for i in ("I1", "I2", "I3")]
    inputs = dict(enumerate(volts + amperes))
    inputs[7] = round(show["F"] * 100)
    inputs.update(enumerate(low_first("i", show["P"]), 8))
    inputs.update(enumerate(low_first("Q", show["E"]), 12))
    inputs[16] = round(show["T"] * 10)
    inputs[17] = 0x8000 if sensor is None else round(sensor * 10) & 0xFFFF
    inputs[18] = show["S"]
    return {4: inputs, 3: {100: show["MODE"]}}


class Meter:
    def __init__(self, how):
        self.how, self.asked, self.connections = how, 0, 0
        self.lock, self.taken = threading.Lock(), False

    def answer(self, station, body):
        """The answer to one request; None is silence."""
        self.asked += 1
        function, start, count = struct.unpack(">BHH", body[:5]) if len(body) >= 5 else (body[0], 0, 0)
        refuse = lambda code: bytes([function | 0x80, code])
        tables = registers(DISPLAY, self.how.sensor)
        if station != 1 and not self.how.any_station:
            return None
        if function not in tables:
            return refuse(1)
        if not 1 <= count <= self.how.limit:
            return None if self.how.mute else refuse(3)
        if self.how.busy and self.asked % self.how.busy == 0:
            return refuse(6)
        words = [tables[function].get(start + i) for i in range(count)]
        if None in words:
            return refuse(2)
        return bytes([function, 2 * count]) + struct.pack(f">{count}H", *words)

    def talk(self, peer):
        def take(count):
            data = b""
            while len(data) < count:
                more = peer.recv(count - len(data))
                if not more:
                    raise ConnectionError
                data += more
            return data

        with peer:
            peer.settimeout(self.how.idle)
            try:
                while True:
                    transaction, _, length, station = struct.unpack(">HHHB", take(7))
                    body = self.answer(station, take(length - 1))
                    time.sleep(self.how.delay / 1000)
                    if body is None:
                        continue
                    told = station if self.how.says is None else self.how.says
                    whole = struct.pack(">HHHB", transaction, 0, len(body) + 1, told) + body
                    # small processors send what they have
                    peer.sendall(whole[:5])
                    time.sleep(0.01)
                    peer.sendall(whole[5:])
                    if self.how.once:
                        return
            except (ConnectionError, TimeoutError, OSError):
                pass

    def only(self, peer):
        with self.lock:
            free, self.taken = not self.taken, True
        if not free:
            # a second client is let in and shown the door
            peer.close()
            return
        self.connections += 1
        try:
            self.talk(peer)
        finally:
            time.sleep(self.how.linger)
            self.taken = False


def main():
    options = argparse.ArgumentParser()
    options.add_argument("--port", type=int, default=0)
    options.add_argument("--idle", type=float, default=5.0, help="closes after so many seconds of silence")
    options.add_argument("--busy", type=int, default=7, help="every n-th request finds it busy; 0: never")
    options.add_argument("--delay", type=float, default=30, help="milliseconds before an answer")
    options.add_argument("--sensor", type=float, help="what the external sensor measures, if there is one")
    options.add_argument("--once", action="store_true", help="closes after every answer")
    options.add_argument("--linger", type=float, default=0, help="seconds until it lets in the next client")
    options.add_argument("--limit", type=int, default=20, help="most registers in one request")
    options.add_argument("--mute", action="store_true", help="says nothing to a request that is too long")
    options.add_argument("--says", type=int, help="answers under this unit identifier")
    options.add_argument("--any-station", action="store_true", help="does not look whom a request is for")
    meter = Meter(options.parse_args())
    with socket.create_server(("127.0.0.1", meter.how.port)) as server:
        print(f"127.0.0.1:{server.getsockname()[1]}", flush=True)
        while True:
            peer, _ = server.accept()
            peer.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
            threading.Thread(target=meter.only, args=(peer,), daemon=True).start()


if __name__ == "__main__":
    main()
