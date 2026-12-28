# Phase 8 / 05b — Modbus against another implementation

**Goal:** A mistake that the reader and the simulator share shows before a real device shows it.

**To do**
- A server made with pymodbus with every type, area, scale, offset and bit of the language, asked by
  `plantgate read`; the bytes are encoded by Python, not by us.
- A client of pymodbus asks the simulated devices; writing is refused.

**Done when:** check.sh is clean; the test runs in CI; push.

**Out of scope:** Serial lines, real devices, speed.
