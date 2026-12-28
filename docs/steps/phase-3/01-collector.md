# Phase 3 / 01 — Tag store and collector

**Goal:** Live values of a plant in memory, read from its devices.

**To do**
- New crate `plantgate-runtime` (depends on core and modbus, no external crates, D-037).
- `Store`: for every tag the raw value, the time (Unix ms) and a quality: `good`, `bad` (the
  device refused or sent nonsense), `offline` (no connection), `none` (never read). A bad value
  keeps the last good one next to its quality. Readers get a consistent snapshot; a version
  number per tag says what changed since a given moment.
- Read plan: the sources of a device and station are joined into blocks (same area, small gaps,
  within the limits of the protocol). A refused block is divided until the bad address is alone,
  so that one wrong address does not take its neighbours with it.
- Collector: one thread per device, a fixed scan period (1 s), requests by the clock and not
  after a pause, connection lost → `offline` at once and retries with growing pauses (1 to 30 s).
- `--device ADDRESS=ADDRESS` replaces a device address of the plant, for tests and simulators.
- `plantgate read <path>`: one scan as a table with quality.

**Done when:** check.sh is clean; every tag of every example read from the served simulator has
the simulator's value; a device that dies and comes back is `offline` and `good` again, a wrong
address makes only its own tag `bad`; push.

**Out of scope:** Modbus RTU on a serial port (needs a dependency or platform code: its own
step), writing, history.
