# Phase 1 / 05 — Serve the simulated plant

**Goal:** `plantgate sim <path> --serve` answers on Modbus TCP like the plant's devices would.

**To do**
- Map the plant's sources to register images: one listener per device, ports from
  `--port-base` on 127.0.0.1, printed at the start; Modbus RTU devices are served over TCP too
  and marked so.
- Real time: steps follow the clock, `--speed N` runs faster; a late step is caught up, never
  skipped, so the values stay those of the stepped run.
- `--scenario` works while serving.
- A test reads every tag of every example back over Modbus and compares it with the simulation,
  within the resolution of its scale.
- `plantgate check` for sources that cannot hold their range (a range of 0..100000 in a u16
  with scale 1) as a diagnostic with a golden test.

**Done when:** check.sh is clean; the read-back test passes for all three examples; push.

**Out of scope:** A tag store, history, any UI.
