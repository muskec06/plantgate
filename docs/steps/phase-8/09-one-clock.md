# Phase 8 / 09 — The clock is read in one kind of place

**Goal:** Same input, same bytes (D-011) holds today because nobody broke it. From now on clippy refuses a
reading of the system clock where output is derived, so the rule is checked and not remembered.

**To do**
- `clippy.toml` with `disallowed-methods` for `now` and `elapsed` of `std::time::SystemTime` and `std::time::Instant`, each
  with a reason in one line ("take the time as an argument").
- Allowed by name, with the reason beside the `allow`: what talks to a device, the network or the disk (the
  collector, the web server, the Modbus client and server, the command program, the CLI, and `door.rs` of
  `stationowl-revisions`, which gives every knock a name of its own) and tests that measure how long something takes.
  `stationowl-core`, `-sim`, `-layout`, `-svg`, the alarm engine and the desk get no `allow` outside tests.
- `stationowl_runtime::now()` stays the one function the adapters call for the time of day.
- CLAUDE.md, core rules: one sentence that says where the clock may be read.

**Done when:** check.sh is clean; a `SystemTime::now()` put into `stationowl-layout` on purpose fails with the
reason; the handoff note lists every `allow` and their number; push.

**Out of scope:** Random numbers (none are used); the TypeScript of the page; how the adapters measure time-outs.
