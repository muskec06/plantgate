#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""stationowl against the energy meter in tests/device, which has the manners of real devices: it
counts from 1 in its manual, sends the low word first, lets in one client, hangs up, is busy, and
takes only short requests. It is no real device, but it knows nothing of stationowl either.
One case is the whole of phase 10: beside the meter, which has no sensor, a broker with TLS whose
certificate is exchanged while `serve` runs.
Needs a debug build and openssl; the cases run at the same time, in about ten seconds.
"""

import concurrent.futures
import csv
import io
import json
import pathlib
import runpy
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROGRAM = ROOT / "target" / "debug" / "stationowl"
METER, PLANT = ROOT / "tests/device/meter.py", ROOT / "tests/device/meter.plant"
DEVICE = "192.168.1.50:502"
SENSOR = -7.5
WATCHED = 8  # seconds
STATES = {"LOSS": (0, "off", "on"), "OVER": (1, "off", "on"), "RELAY": (2, "off", "on")}

shown = runpy.run_path(str(METER))["DISPLAY"]
DISPLAY = {k: v for k, v in shown.items() if k not in ("S", "MODE")} | {"TX": SENSOR}
DISPLAY["P"], DISPLAY["E"] = shown["P"] / 1000, shown["E"] / 1e6
DISPLAY |= {k: names[shown["S"] >> bit & 1] for k, (bit, *names) in STATES.items()}
DISPLAY["MODE"] = ["start", "measuring", "fault"][shown["MODE"]]


def start(*args):
    child = subprocess.Popen([str(a) for a in args], stdout=subprocess.PIPE, text=True)
    return child, child.stdout.readline().split()[0]


def like(told, wanted):
    if isinstance(wanted, str):
        return told == wanted
    # as many digits as the range deserves
    return told != "" and abs(float(told) - wanted) <= 0.0501


def once(there):
    """What `read` says that the display does not."""
    done = subprocess.run([PROGRAM, "read", PLANT, "--csv", *there], capture_output=True, text=True, timeout=60)
    rows = {r["tag"].removeprefix("M/"): r for r in csv.DictReader(io.StringIO(done.stdout))}
    wrong = [f"{t} is {r['value']} {r['quality']}, not {DISPLAY[t]}" for t, r in rows.items()
             if r["quality"] != "good" or not like(r["value"], DISPLAY[t])]
    return wrong + [f"{t} is missing" for t in DISPLAY.keys() - rows.keys()]


def watched(there, period):
    """Everything that was not good while `serve` ran, after everything was good for the first time."""
    server, base = start(PROGRAM, "serve", PLANT, "--port", "0", "--period", period, *there)
    ask = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    faults, first, end = set(), False, time.monotonic() + WATCHED
    try:
        while time.monotonic() < end:
            with ask.open(f"{base}/api/values", timeout=5) as answer:
                values = json.load(answer)["values"]
            wrong = {f"{v['tag']} {v['quality']}" for v in values if v["quality"] != "good"}
            first = first or not wrong
            faults |= wrong if first else set()
            time.sleep(0.05)
    finally:
        server.kill()
        server.wait()
    return sorted(faults) if first else ["not everything was good at the same time"]


def well(how, period=1):
    """Everything is read, and stays good."""
    meter, address = start(sys.executable, METER, "--sensor", SENSOR, *how)
    try:
        there = ("--device", f"{DEVICE}={address}")
        return once(there) or watched(there, period)
    finally:
        meter.kill()
        meter.wait()


def told(how, quality, words):
    """It cannot be read; the values say so, and --raw says why."""
    meter, address = start(sys.executable, METER, "--sensor", SENSOR, *how)
    try:
        there = ("--device", f"{DEVICE}={address}")
        wrong = once(there)
        faults = [w for w in wrong if f" {quality}," not in w]
        faults += [] if len(wrong) == len(DISPLAY) else ["a value is good"]
        done = subprocess.run([PROGRAM, "read", PLANT, "--raw", "M/F", *there], capture_output=True, text=True, timeout=60)
        return faults + ([] if words in done.stdout + done.stderr else [f"--raw says: {done.stdout}{done.stderr}"])
    finally:
        meter.kill()
        meter.wait()


def without_sensor():
    """Its number for "no value" is no temperature and no alarm; without the plant saying so, `read` and --raw warn."""
    meter, address = start(sys.executable, METER)
    try:
        there = ("--device", f"{DEVICE}={address}")
        wrong = once(there)
        faults = [] if wrong == [f"TX is  bad, not {SENSOR}"] else [f"read: {wrong}"]
        server, base = start(PROGRAM, "serve", PLANT, "--port", "0", *there)
        try:
            ask = urllib.request.build_opener(urllib.request.ProxyHandler({}))
            time.sleep(2.5)
            for what, right in (("values", lambda v: v["tag"] != "M/TX" or v["quality"] == "bad"), ("alarms", lambda a: False)):
                with ask.open(f"{base}/api/{what}", timeout=5) as answer:
                    faults += [f"serve: {x}" for x in json.load(answer)[what] if not right(x)]
        finally:
            server.kill()
            server.wait()
        with tempfile.TemporaryDirectory() as folder:
            naive = pathlib.Path(folder) / "naive.plant"
            naive.write_text(PLANT.read_text().replace(" absent 0x8000", ""))
            for plant, how, words in ((naive, [], "outside the range: M/TX "), (naive, ["--raw", "M/TX"], "write 'absent 0x8000'"),
                                      (PLANT, ["--raw", "M/TX"], "0x8000 means 'no value' in this plant")):
                said = subprocess.run([PROGRAM, "read", plant, *how, *there], capture_output=True, text=True, timeout=60).stdout
                faults += [] if words in said else [f"{' '.join(how)} says: {said}"]
        return faults
    finally:
        meter.kill()
        meter.wait()


class Front:
    """TLS in front of a simulated broker, which has none."""

    def __init__(self, behind, certificate, port=0):
        self.context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.context.load_cert_chain(f"{certificate}.pem", f"{certificate}.key")
        self.behind, self.open, self.running = behind, [], True
        self.door = socket.create_server(("127.0.0.1", port))
        self.port = self.door.getsockname()[1]
        threading.Thread(target=self.take, daemon=True).start()

    def take(self):
        while self.running:
            try:
                plain = self.door.accept()[0]
                plain.settimeout(5)
                secret = self.context.wrap_socket(plain, server_side=True)
                inside = socket.create_connection(self.behind)
            except OSError:  # also whoever does not trust the certificate
                continue
            self.open += [secret, inside]
            # a TLS socket bears no two threads at once, so one looks at both ends in turn
            threading.Thread(target=self.carry, args=(secret, inside), daemon=True).start()

    def carry(self, secret, inside):
        for end in (secret, inside):
            end.settimeout(0.02)
        try:
            while self.running:
                for a, b in ((secret, inside), (inside, secret)):
                    try:
                        data = a.recv(65536)
                    except TimeoutError:
                        continue
                    if not data:
                        return
                    b.sendall(data)
        except OSError:
            pass
        finally:
            secret.close()
            inside.close()

    def close(self):
        self.running = False
        # wakes accept, which would hold the port otherwise
        self.door.shutdown(socket.SHUT_RDWR)
        self.door.close()
        for end in self.open:
            try:
                end.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass


def certificate(folder, name, authority):
    """NAME.pem and NAME.key for broker.example; without an authority it is one itself."""
    more = ["-CA", f"{authority}.pem", "-CAkey", f"{authority}.key", "-addext", "basicConstraints=critical,CA:FALSE",
            "-addext", "subjectAltName=DNS:broker.example"] if authority else []
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", f"/CN={name}",
                    "-keyout", f"{name}.key", "-out", f"{name}.pem", *more], cwd=folder, check=True, capture_output=True)


WELL = """unit B
  generic W
  measure pressure PT on W range 0..10 bar
  source mqtt tls "broker.example:8883"
    PT topic "{unit}/{tag}" stale 5 s
"""


def all_of_it():
    """The meter without its sensor, which hangs up, and a broker with TLS, watched by one server."""
    meter, address = start(sys.executable, METER, "--once")
    children, front, faults = [meter], None, []
    try:
        with tempfile.TemporaryDirectory() as folder, open(f"{folder}/said", "w+") as said:
            at = pathlib.Path(folder)
            for name, authority in (("ours", None), ("strange", None), ("good", "ours"), ("bad", "strange")):
                certificate(folder, name, authority)
            (at / "well.plant").write_text(WELL)
            (at / "plant").mkdir()
            (at / "plant/all.plant").write_text(PLANT.read_text() + WELL)
            broker = subprocess.Popen([PROGRAM, "sim", at / "well.plant", "--serve", "--port-base", "17040"],
                                      stdout=subprocess.PIPE, text=True)
            children.append(broker)
            near = broker.stdout.readline().split(" is at plain:")[1].split()[0].split(":")
            behind = (near[0], int(near[1]))
            front = Front(behind, at / "good")
            port = front.port
            there = ["--device", f"{DEVICE}={address}", "--device", f"broker.example:8883=127.0.0.1:{port}"]
            server = subprocess.Popen([PROGRAM, "serve", at / "plant", "--port", "0", "--authority", at / "ours.pem", *there],
                                      stdout=subprocess.PIPE, stderr=said, text=True)
            children.append(server)
            base = server.stdout.readline().split()[0]
            ask = urllib.request.build_opener(urllib.request.ProxyHandler({}))

            def until(what, well):
                """Waits for the value of the broker; the meter is as it should be all the time."""
                end = time.monotonic() + 15
                while time.monotonic() < end:
                    with ask.open(f"{base}/api/values", timeout=5) as answer:
                        values = {v["tag"]: v["quality"] for v in json.load(answer)["values"]}
                    meter_well = all(q == ("bad" if t == "M/TX" else "good") for t, q in values.items() if t != "B/PT")
                    if meter_well and values["B/PT"] == well:
                        return
                    if begun and not meter_well:
                        faults.append(f"{what}: the meter has {values}")
                        return
                    time.sleep(0.05)
                faults.append(f"{what}: {values}")

            begun = False
            until("at the start", "good")
            begun = True
            front.close()
            until("the broker is gone", "offline")
            front = Front(behind, at / "bad", port)
            time.sleep(4)
            until("a strange certificate", "offline")
            front.close()
            front = Front(behind, at / "good", port)
            until("the right one again", "good")
            with ask.open(f"{base}/api/alarms", timeout=5) as answer:
                faults += [f"alarm: {a}" for a in json.load(answer)["alarms"]]
            said.seek(0)
            words = said.read().splitlines()
            if len(words) != 1 or "broker broker.example:8883: " not in words[0] or "nobody who is trusted here" not in words[0]:
                faults.append(f"serve says {words}")
        return faults
    finally:
        if front:
            front.close()
        for child in children:
            child.kill()
            child.wait()


CASES = {
    "without its sensor, beside a broker with TLS": all_of_it,
    "without its sensor": without_sensor,
    "as in its manual": lambda: well([]),
    "hangs up after every answer": lambda: well(["--once"]),
    "hangs up and needs a moment": lambda: well(["--once", "--linger", "0.04"]),
    "hangs up between two readings": lambda: well(["--idle", "0.8"], period=2),
    "busy at every second request": lambda: well(["--busy", "2"]),
    "at most 5 registers in one request": lambda: well(["--limit", "5"]),
    "takes 0.7 s for an answer": lambda: well(["--delay", "700", "--busy", "0"], period=3),
    "always busy": lambda: told(["--busy", "1"], "bad", "Busy: the device had no time"),
    "answers as station 255": lambda: told(["--says", "255"], "offline", "station 1 was asked and station 255 answers"),
}


def main():
    with concurrent.futures.ThreadPoolExecutor(len(CASES)) as pool:
        running = {name: pool.submit(case) for name, case in CASES.items()}
    failed = 0
    for name, case in running.items():
        faults = case.result()
        failed += bool(faults)
        if faults:
            print(f"device: {name}: {'; '.join(faults[:4])}")
    print(f"device: {'FAILED' if failed else 'ok'} ({len(CASES) - 1} manners, {len(DISPLAY)} values each; once beside a broker with TLS)")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
