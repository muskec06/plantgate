#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Measures `stationowl serve` with 5,000 tags on eight devices for one minute.

The devices are the built-in simulator in a second process on the same computer, with another sun
every second, so that power and currents change all the time. One client follows the stream of
changes and a second one asks for a screen every two seconds. Writes results/load-test.json and
prints it as text. Needs Linux (/proc).

With --changes the plant is changed that many times meanwhile (`stationowl apply`), and the result
goes to results/change-test.json. Longer than two minutes it is a test of endurance, which also
notes the memory after the first minute, and the result goes to results/soak-test.json.

With --mqtt the same values come over eight brokers instead, each on a topic of its own, once a second;
the result goes to results/mqtt-test.json. Nothing is asked for then, so there are no scans.
With --tls as well the plant wants TLS, and another process puts it in front of the simulated brokers
(OpenSSL by way of Python); the result goes to results/mqtt-tls-test.json.

With --closing yesterday is there already, a gigabyte as from this plant, and the server closes that day
while it scans, as it does after every midnight; the result goes to results/closing-test.json.

With --year 365 closed days are there already and every inverter has a service, and it is measured how long
services and reports take to answer; the result goes to results/year-test.json.

With --replay it is the same day, and four people look at it meanwhile, each from another hour on and 600 times as
fast, and begin again every ten seconds; the result goes to results/replay-test.json.

  python3 scripts/load-test.py [--seconds 60] [--changes 20 | --closing | --replay | --year | --mqtt [--tls]]
"""

import argparse
import asyncio
import datetime
import json
import multiprocessing
import os
import pathlib
import platform
import re
import ssl
import subprocess
import tempfile
import threading
import time
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
FIELDS, INVERTERS, PORT, WARM = 8, 52, 25020, 5
TLS = 100  # above the port of the broker behind it

YEAR = "report DAILY each day\nreport MONTHLY each month\n"
TEMPLATE = """
template INV{n} "Inverter" medium power
  inverter U rated 50 kW voltage 620 V to bus
  measure power PAC on U range 0..55 kW
  measure energy E on U range 0..10000 MWh
  measure voltage UDC1..UDC4 on U range 0..1000 V
  measure current IDC1..IDC4 on U range 0..30 A
  measure temperature TMP on U range -20..100 C
  state RUN on U values off, standby, running, fault
  alarm RUN == fault priority high "Inverter fault"
  alarm TMP > 80 C delay 60 s deadband 3 C "Inverter hot"
  source modbus tcp "10.0.0.{n}:502"
    PAC input 0 u16 scale 0.01
    E input 1 u32 scale 0.001
    UDC1..UDC4 input 3 u16 scale 0.1
    IDC1..IDC4 input 7 u16 scale 0.01
    TMP input 11 i16 scale 0.1
    RUN input 12 u16

unit PV{n} "Field {n}"
  node bus "Busbar"
  use INV{n} x {inverters} step station 1
  measure irradiance G1 range 0..1500 W/m2
  source modbus tcp "10.0.0.{n}:502" station 200
    G1 input 0 u16 scale 0.1
"""


def over_mqtt(text):
    """Every row on a topic that has its tag in it."""
    text = re.sub(r'source modbus tcp "(10\.0\.0\.\d+):502".*', r'source mqtt "\1:1883"', text)
    return re.sub(r"(?m)^(    \S+) input .*$", r'\1 topic "{unit}/{tag}" stale 5 s', text)


def certificates(folder):
    """An authority and a certificate of the brokers, made by openssl."""
    new = ["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2"]
    for more in (["-keyout", "ca.key", "-out", "ca.pem", "-subj", "/CN=Load"],
                 ["-keyout", "b.key", "-out", "b.pem", "-subj", "/CN=b", "-CA", "ca.pem", "-CAkey", "ca.key",
                  "-addext", "basicConstraints=critical,CA:FALSE",
                  "-addext", "subjectAltName=" + ",".join(f"IP:10.0.0.{n}" for n in range(1, FIELDS + 1))]):
        subprocess.run(new + more, cwd=folder, check=True, capture_output=True)


def front(folder, ready):
    """TLS in front of every simulated broker."""
    async def copy(reader, writer):
        try:
            while data := await reader.read(65536):
                writer.write(data)
                await writer.drain()
        except OSError:
            pass
        finally:
            writer.close()

    async def main():
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(folder / "b.pem", folder / "b.key")

        def carry(port):
            async def carry(reader, writer):
                inside, outside = await asyncio.open_connection("127.0.0.1", port)
                await asyncio.gather(copy(reader, outside), copy(inside, writer))
            return carry

        servers = [await asyncio.start_server(carry(PORT + n), "127.0.0.1", PORT + n + TLS, ssl=context) for n in range(FIELDS)]
        ready.set()
        await asyncio.gather(*(s.serve_forever() for s in servers))

    asyncio.run(main())


def cpu(pid):
    """Seconds of processor time a process has used."""
    fields = pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def memory(pid, key):
    """Megabytes."""
    for line in pathlib.Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith(key + ":"):
            return int(line.split()[1]) / 1024
    raise SystemExit(f"no {key}")


def ask(base, path):
    with urllib.request.urlopen(base + path, timeout=10) as answer:
        return answer.read()


def follow(base, until, out):
    """Notes for every message when it came, how many values it had and the age of its oldest."""
    while time.time() <= until[0]:
        # a changed plant ends the stream; a page comes back too
        follow_one(base, until, out)


def follow_one(base, until, out):
    with urllib.request.urlopen(base + "/api/events", timeout=15) as stream:
        name = ""
        for line in stream:
            now = time.time()
            if now > until[0]:
                return
            if line.startswith(b"event:"):
                name = line[6:].strip()
            elif line.startswith(b"data:") and name == b"values":
                values = json.loads(line[5:])["values"]
                out.append((now, len(values), now * 1000 - min(v["time"] for v in values)))


def look_back(base, begin, until, out):
    """Replays from a time on, again and again: how long the first picture took, and how fast it went by."""
    while time.time() <= until[0]:
        asked, first, last, gone = time.time(), None, None, None
        with urllib.request.urlopen(f"{base}/api/replay?from={begin}&speed=600&values=0&screen=PV1", timeout=30) as stream:
            name = ""
            for line in stream:
                now = time.time()
                if line.startswith(b"event:"):
                    name = line[6:].strip()
                elif line.startswith(b"data:") and name == b"moment":
                    last, gone = json.loads(line[5:])["at"], now
                    first = first or (now, last)
                if now > until[0] or now - asked > 10:
                    break
        if gone > first[0]:
            out.append(((first[0] - asked) * 1000, (last - first[1]) / 1000 / (gone - first[0])))


def change(binary, base, plant, number):
    """Gives one inverter another alarm limit; the time it took in milliseconds."""
    changed = plant.with_name("changed.plant")
    changed.write_text(plant.read_text().replace("alarm TMP > 80 C", f"alarm TMP > {81 + number} C", 1))
    asked = time.time()
    done = subprocess.run([binary, "apply", changed, "--server", base, "--user", "load", "--reason", "test", "--yes"],
                          capture_output=True, text=True)
    if done.returncode != 0:
        raise SystemExit(f"a change failed: {done.stdout[-500:]}{done.stderr}")
    return (time.time() - asked) * 1000


def share(sorted_values, part):
    return sorted_values[min(len(sorted_values) - 1, int(len(sorted_values) * part))]


def measure(folder, seconds, changes, mqtt, tls, closing, year, replay):
    plant, scenario, data = folder / "load.plant", folder / "sun.scenario", folder / "history"
    fields = range(1, FIELDS + 1)
    text = "".join(TEMPLATE.format(n=n, inverters=INVERTERS) for n in fields)
    if year:
        service = '\n  service FAN "Clean the fan" on U every 4000 h or 12 months\n  alarm RUN =='
        text = YEAR + text.replace("\n  alarm RUN ==", service)
    plant.write_text((over_mqtt(text).replace("source mqtt", "source mqtt tls") if tls else over_mqtt(text)) if mqtt else text)
    # up and down between 400 and 1000 W/m2, never the same twice in a row
    suns = [f"at {t} s set PV{n}/G1 {400 + (t * 37 + n * 50) % 600} W/m2" for t in range(1, seconds + 60) for n in fields]
    scenario.write_text('scenario "Clouds"\n' + "\n".join(suns) + f"\nrun {seconds + 120} s\n")
    binary = ROOT / "target/release/stationowl"
    if closing or year:
        subprocess.run([ROOT / "target/release/examples" / ("year" if year else "day"), plant, data], check=True)
    simulator = subprocess.Popen(
        [binary, "sim", plant, "--serve", "--port-base", str(PORT), "--scenario", scenario, "--csv"],
        stdout=subprocess.PIPE, text=True)
    server = helper = None
    try:
        for _ in fields:
            line = simulator.stdout.readline()
            if " is at " not in line:
                raise SystemExit(f"the simulator did not start: {line}")
        devices = [x for n in fields for x in ("--device", f"10.0.0.{n}:{1883 if mqtt else 502}=127.0.0.1:{PORT + n - 1 + (TLS if tls else 0)}")]
        if tls:
            certificates(folder)
            ready = multiprocessing.Event()
            helper = multiprocessing.Process(target=front, args=(folder, ready), daemon=True)
            helper.start()
            if not ready.wait(10):
                raise SystemExit("TLS did not start")
            devices += ["--authority", folder / "ca.pem"]
        server = subprocess.Popen([binary, "serve", plant, "--port", "0", "--data", data, *devices],
                                  stdout=subprocess.PIPE, text=True)
        base, started, closed = server.stdout.readline().split()[0], time.time(), None
        time.sleep(WARM)
        until, seen = [float("inf")], []
        follower = threading.Thread(target=follow, args=(base, until, seen), daemon=True)
        follower.start()
        looked = []
        for n in range(4 if replay else 0):
            midnight = int(time.time()) // 86400 * 86400
            begin = (midnight - (4 * n + 2) * 3600) * 1000
            threading.Thread(target=look_back, args=(base, begin, until, looked), daemon=True).start()
        size = lambda: sum(f.stat().st_size for f in data.iterdir() if f.is_file())
        before, begun = json.loads(ask(base, "/api/status")), time.time()
        used, simulated, bytes_before = cpu(server.pid), cpu(simulator.pid), size()
        screens, applied, first = [], [], None
        while time.time() - begun < seconds:
            asked = time.time()
            ask(base, "/screens/PV1.svg")
            screens.append((time.time() - asked) * 1000)
            if first is None and time.time() - begun >= 60:
                first = memory(server.pid, "VmRSS")
            if closed is None and any(f.stat().st_size > 0 for f in data.glob("figures-*")):
                closed = time.time() - started
            if len(applied) < changes:
                applied.append(change(binary, base, plant, len(applied)))
            time.sleep(max(0, min(2, begun + seconds - time.time())))
        lasted = time.time() - begun
        used, simulated = cpu(server.pid) - used, cpu(simulator.pid) - simulated
        after, grown = json.loads(ask(base, "/api/status")), size() - bytes_before
        until[0] = 0
        power = next(t["id"] for t in json.loads(ask(base, "/api/plant"))["tags"] if t["id"].endswith("/PAC"))
        asked = time.time()
        ask(base, f"/api/history?tag={power}&points=500")
        trend = (time.time() - asked) * 1000
        answers = {}
        if year:
            # the last one is what every page asks for that is open
            for name, path in [("services_first", "/api/services"), ("report_day", "/api/reports?name=DAILY"),
                               ("report_month", "/api/reports?name=MONTHLY"), ("services_again", "/api/services"),
                               ("services_count", "/api/services?count=1")]:
                asked = time.time()
                body = ask(base, path)
                answers[name + "_ms"] = round((time.time() - asked) * 1000, 1)
                if name == "services_first":
                    answers["services"] = len(json.loads(body)["services"])
            answers["closed_days_mb"] = round(sum(f.stat().st_size for f in data.glob("figures-*")) / 1e6, 1)
        # the first message holds every tag
        seen = [s for s in seen[1:] if s[0] >= begun]
        ages = sorted(age for _, _, age in seen)
        scans = after["scans"] - before["scans"]
        return {
            "tags": after["tags"],
            "devices": FIELDS,
            "seconds": round(lasted, 1),
            "tags_good_at_end": after["good"],
            "protocol": "mqtt tls" if tls else "mqtt" if mqtt else "modbus tcp",
            "scans": scans,
            "scans_expected": 0 if mqtt else round(lasted * FIELDS),
            "scans_late": after["late_scans"] - before["late_scans"],
            "changed_values_per_second": round(sum(n for _, n, _ in seen) / lasted),
            "cpu_percent_of_one_core": round(100 * used / lasted, 1),
            "simulator_cpu_percent_of_one_core": round(100 * simulated / lasted, 1),
            "memory_mb": round(memory(server.pid, "VmRSS"), 1),
            "memory_peak_mb": round(memory(server.pid, "VmHWM"), 1),
            "history_mb_per_hour": round(grown / lasted * 3600 / 1e6, 1),
            "read_to_client_ms_median": round(share(ages, 0.5)),
            "read_to_client_ms_99_percent": round(share(ages, 0.99)),
            "screen_ms_median": round(share(sorted(screens), 0.5), 1),
            "trend_ms": round(trend, 1),
        } | ({"changes": len(applied), "change_ms_median": round(share(sorted(applied), 0.5))} if changes else {}) | (
            {"memory_mb_after_a_minute": round(first, 1)} if seconds > 120 else {}) | (
            {"day_closed_after_seconds": closed and round(closed)} if closing else {}) | ({
            "people_looking_back": 4,
            "replays": len(looked),
            "replay_first_ms_median": round(share(sorted(w for w, _ in looked), 0.5)),
            "replay_first_ms_longest": round(max(w for w, _ in looked)),
            "replay_times_as_fast_median": round(share(sorted(f for _, f in looked), 0.5)),
        } if replay else {}) | answers
    finally:
        for process in (server, simulator, helper):
            if process and process is helper:
                process.kill()
                process.join()
            elif process:
                process.kill()
                process.wait()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--seconds", type=int, default=60)
    parser.add_argument("--changes", type=int, default=0)
    parser.add_argument("--closing", action="store_true")
    parser.add_argument("--replay", action="store_true")
    parser.add_argument("--year", action="store_true")
    parser.add_argument("--mqtt", action="store_true")
    parser.add_argument("--tls", action="store_true")
    arguments = parser.parse_args()
    if arguments.tls and not arguments.mqtt:
        parser.error("--tls needs --mqtt")
    arguments.closing |= arguments.replay
    seconds, changes = arguments.seconds, arguments.changes
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "stationowl-cli"], cwd=ROOT, check=True)
    if arguments.closing or arguments.year:
        example = ["cargo", "build", "--release", "-q", "-p", "stationowl-runtime", "--example", "year" if arguments.year else "day"]
        subprocess.run(example, cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory(prefix="stationowl-load-") as folder:
        result = measure(pathlib.Path(folder), seconds, changes, arguments.mqtt, arguments.tls, arguments.closing, arguments.year, arguments.replay)
    models = [line.split(":", 1)[1].strip() for line in open("/proc/cpuinfo") if line.startswith("model name")]
    machine = {
        "processor": models[0] if models else platform.machine(),
        "cores": os.cpu_count(),
        "system": f"{platform.system()} {platform.release()}",
        "date": datetime.datetime.now(datetime.timezone.utc).date().isoformat(),
    }
    name = "mqtt-tls" if arguments.tls else "mqtt" if arguments.mqtt else "soak" if seconds > 120 else "change" if changes else "replay" if arguments.replay else "closing" if arguments.closing else "year" if arguments.year else "load"
    out = ROOT / "results" / f"{name}-test.json"
    out.parent.mkdir(exist_ok=True)
    out.write_text(json.dumps({"machine": machine, "result": result}, indent=2) + "\n")
    for key, value in {**machine, **result}.items():
        print(f"{key.replace('_', ' '):36}{value}")


main()
