# Phase 7 / 02 — A process that may write

**Goal:** Only one small program can build a writing frame.

**To do**
- Crate `plantgate-command` with Modbus functions 5 and 6 (one coil, one register; nothing else is needed for D-070); no other crate depends on it, and a test
  reads that from `cargo metadata` (D-028 stays true for the rest).
- `plantgate command` as its own process with its own list of who may (D-071: given to a person, no role brings it); it refuses every address that is not
  this computer (D-072).
- A pump that was commanded by hand leaves its automatic control in the simulator (`Machine::manual`),
  and D-070 has no command that gives it back: decide what the simulated PLC does (for example
  that `reset` gives it back) and write it down.
- The simulator takes writes; the server for reading still refuses them.

**Done when:** check.sh is clean; tests: a write to another computer is refused, the collector cannot write; push.

**Out of scope:** The page.
