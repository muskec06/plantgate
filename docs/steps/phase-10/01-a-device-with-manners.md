# Phase 10 / 01 — A device with the manners of a real one

**Goal:** Until there is a real device, one that is simulated without our own code shows what breaks (D-107).

**To do**
- `tests/device`: an invented energy meter with a manual as makers write it; Python's standard library only.
  One client, hangs up, is busy, short requests, holes, low word first, another station in its answer.
- `scripts/device-test.py`: `read`, `read --raw` and `serve` against it; part of check.sh.
- What it shows about connections is corrected in the collector.
- Somebody who does not know the repository connects it with the guide alone; what they stumble over is corrected.

**Done when:** the program before this step fails and the one after it passes; check.sh and CI are green.

**Out of scope:** a number that means "no value" (02), a time limit that can be set, Modbus over a serial line.
