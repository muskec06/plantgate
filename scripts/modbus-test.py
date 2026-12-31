#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Modbus against an implementation by others, both ways: `stationowl read` asks a server made with
pymodbus, and a pymodbus client asks the simulated devices of `stationowl sim --serve`. The
simulator and the reader of stationowl share their code, so a mistake on both sides would show in
no other test. Needs `pip install pymodbus==3.17.0` (BSD, for this test only) and a debug build.
"""

import asyncio
import csv
import io
import pathlib
import socket
import struct
import subprocess
import sys
import tempfile
import threading

import pymodbus
from pymodbus.client import ModbusTcpClient
from pymodbus.server import ModbusTcpServer
from pymodbus.simulator import DataType, SimData, SimDevice

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROGRAM = ROOT / "target" / "debug" / "stationowl"

PLANT = """plant "Every type"
unit A "Types"
  generic X "Device"
  measure power PU16 on X range 0..700 kW
  measure temperature TI16 on X range -200..200 C
  measure hours HU32 on X range 0..100000000 h
  measure power PI32 on X range -3000000..3000000 kW
  measure pressure PF32 on X range -10..10 bar
  measure level LOFF on X
  measure pressure CDAB, BADC, DCBA on X range -10..10 bar
  measure energy WIDE, BACK on X range 0..100000000 MWh
  measure hours SWAP on X range 0..100000000 h
  measure voltage UH1..UH3 on X range 0..1000 V
  state BIT0, BIT9, BIT15 on X
  state CO on X
  state DI1..DI3 on X
  state MODE on X values off, slow, fast
  measure level FAR on X
  source modbus tcp "10.0.0.1:502" station 7
    PU16 input 0 u16 scale 0.01
    TI16 input 1 i16 scale 0.1
    HU32 input 2 u32
    PI32 input 4 i32 scale 0.001
    PF32 input 6 f32
    LOFF input 8 u16 scale 0.01 offset -10
    CDAB input 9 f32 order cdab
    BADC input 11 f32 order badc
    DCBA input 13 f32 order dcba
    SWAP input 15 u32 order cdab
    WIDE input 17 u64 scale 0.000001
    BACK input 21 f64 order cdab
    UH1..UH3 holding 0 u16
    BIT0 holding 10 bit 0
    BIT9 holding 10 bit 9
    BIT15 holding 10 bit 15
    CO coil 3
    DI1..DI3 discrete 20
    MODE holding 11 u16
  source modbus tcp "10.0.0.1:502" station 9
    FAR holding 65535 u16
"""
# encoded by Python, high word first unless the name says otherwise; `read` shows as many digits as the range deserves
INPUT = struct.pack(">HhIifH", 65535, -1234, 4_000_000_000 // 50, -2_147_483_648, -1.25, 5000)
A, B, C, D = struct.pack(">f", 7.25)
INPUT += bytes([C, D, A, B, B, A, D, C, D, C, B, A]) + struct.pack(">HH", 80_000_000 % 65536, 80_000_000 // 65536)
INPUT += struct.pack(">Q", 81_234_567_000_000) + struct.pack(">4H", *reversed(struct.unpack(">4H", struct.pack(">d", 4321.5))))
HOLDING = [230, 231, 232, 0, 0, 0, 0, 0, 0, 0, 0b1000_0000_0000_0001, 2]
COILS, DISCRETE = [False, False, False, True], [False] * 20 + [True, False, True]
WANTED = {
    "PU16": 655.35, "TI16": -123.4, "HU32": 80_000_000, "PI32": -2_147_483.648, "PF32": -1.25, "LOFF": 40,
    "CDAB": 7.25, "BADC": 7.25, "DCBA": 7.25, "SWAP": 80_000_000, "WIDE": 81_234_567, "BACK": 4321.5,
    "UH1": 230, "UH2": 231, "UH3": 232, "BIT0": "on", "BIT9": "off", "BIT15": "on", "CO": "on",
    "DI1": "on", "DI2": "off", "DI3": "on", "MODE": "fast", "FAR": 77,
}


def free():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def told(*args):
    return subprocess.run([PROGRAM, *map(str, args)], capture_output=True, text=True, timeout=30)


def registers(values, at=0):
    return [SimData(at, values=values, datatype=DataType.REGISTERS)]


def device(number, coils, discrete, holding, inputs):
    return SimDevice(number, simdata=(coils, discrete, holding, inputs))


def serve(port, ready):
    async def run():
        inputs = [w[0] for w in struct.iter_unpack(">H", INPUT)]
        bits = lambda values: [SimData(0, values=values, datatype=DataType.BITS)]
        none = registers([0])
        seven = device(7, bits(COILS), bits(DISCRETE), registers(HOLDING), registers(inputs))
        nine = device(9, bits([False]), bits([False]), registers([77], 65535), none)
        server = ModbusTcpServer([seven, nine], address=("127.0.0.1", port))
        await server.serve_forever(background=True)
        ready.set()
        await asyncio.sleep(60)

    asyncio.run(run())


def reading(folder):
    """What stationowl reads from the server of others."""
    plant, port, ready = folder / "types.plant", free(), threading.Event()
    plant.write_text(PLANT, encoding="utf-8")
    threading.Thread(target=serve, args=(port, ready), daemon=True).start()
    if not ready.wait(10):
        return ["the server of pymodbus did not start"]
    done = told("read", plant, "--csv", "--device", f"10.0.0.1:502=127.0.0.1:{port}")
    rows = {r["tag"].removeprefix("A/"): r for r in csv.DictReader(io.StringIO(done.stdout))}
    faults = [] if done.returncode == 0 else [f"read ended with {done.returncode}: {done.stderr}"]
    for tag, wanted in WANTED.items():
        row = rows.get(tag, {"value": "nothing", "quality": ""})
        try:
            same = abs(float(row["value"]) - wanted) < 0.051 if not isinstance(wanted, str) else row["value"] == wanted
        except ValueError:
            same = False
        if not same or row["quality"] != "good":
            faults.append(f"{tag} is {row['value']} {row['quality']}, not {wanted}")
    return faults


def answering():
    """What a client of others reads from the simulated devices."""
    plant, port, faults = ROOT / "examples" / "pump-station", free(), []
    server = subprocess.Popen([PROGRAM, "sim", plant, "--serve", "--port-base", str(port)], stdout=subprocess.PIPE, text=True)
    try:
        if " is at " not in server.stdout.readline():
            return ["the simulated devices did not start"]
        with ModbusTcpClient("127.0.0.1", port=port, timeout=5) as client:
            levels = client.read_input_registers(100, count=3, device_id=1)
            if levels.isError() or not all(5000 < level < 7000 for level in levels.registers[:2]):
                faults.append(f"the levels are {levels}")
            valve = client.read_discrete_inputs(0, count=1, device_id=1)
            if valve.isError() or valve.bits[0] is not True:
                faults.append(f"the open valve is {valve}")
            for what, wrong, code in [
                ("an address that is not there", lambda: client.read_input_registers(9000, count=1, device_id=1), 2),
                ("a write of a register", lambda: client.write_register(100, 1, device_id=1), 1),
                ("a write of a coil", lambda: client.write_coil(0, True, device_id=1), 1),
            ]:
                answer = wrong()
                if not answer.isError() or answer.exception_code != code:
                    faults.append(f"{what} gives {answer}")
    finally:
        server.kill()
        server.wait()
    return faults


def commanded():
    """A client of others writes a command of the plant to its simulated device."""
    plant, port, faults = ROOT / "examples" / "hydraulic-unit", free(), []
    server = subprocess.Popen([PROGRAM, "sim", plant, "--serve", "--port-base", str(port)], stdout=subprocess.PIPE, text=True)
    try:
        if " is at " not in server.stdout.readline():
            return ["the simulated devices did not start"]
        with ModbusTcpClient("127.0.0.1", port=port, timeout=5) as client:
            who = client.read_device_information(read_code=1, object_id=0, device_id=1)
            if who.isError() or who.information != {0: b"stationowl", 1: b"simulator", 2: b"1"}:
                faults.append(f"the simulator says it is {who}")
            for what, answer, code in [
                ("stopping P1", client.write_coil(2, True, device_id=1), None),
                ("closing Y9", client.write_register(100, 2, device_id=1), None),
                ("a value without a meaning", client.write_register(100, 7, device_id=1), 3),
                ("a coil without a command", client.write_coil(50, True, device_id=1), 2),
                ("a block of registers", client.write_registers(100, [1], device_id=1), 1),
            ]:
                if (answer.exception_code if answer.isError() else None) != code:
                    faults.append(f"{what} gives {answer}")
    finally:
        server.kill()
        server.wait()
    return faults


def main():
    with tempfile.TemporaryDirectory() as folder:
        faults = reading(pathlib.Path(folder)) + answering() + commanded()
    if faults:
        sys.exit("modbus: " + "\n".join(faults))
    print(f"modbus: ok ({len(WANTED)} values read from pymodbus {pymodbus.__version__}, its client reads and commands ours, other writes are refused)")


if __name__ == "__main__":
    main()
