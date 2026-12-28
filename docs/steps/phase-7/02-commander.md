# Phase 7 / 02 — A process that may write

**Goal:** Only one small program can build a writing frame.

**To do**
- Crate `plantgate-command` with Modbus functions 5, 6 and 16; no other crate depends on it, and a test
  reads that from `cargo metadata` (D-028 stays true for the rest).
- `plantgate command` as its own process with its own list of who may; it refuses every address that is not
  this computer.
- The simulator takes writes; the server for reading still refuses them.

**Done when:** check.sh is clean; tests: a write to another computer is refused, the collector cannot write; push.

**Out of scope:** The page.
