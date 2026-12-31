# Phase 9 / 02 — What the device really sends

**Goal:** With a real device in front of them, a person finds a wrong address, type or order in minutes.

**To do**
- `stationowl read --raw <tag>`: the registers in hex, and the value as each type and order that fits its
  length would give it, the written one marked. Short; asks for nothing beyond the registers of the tag.
- Types of 64 bits (`u64 i64 f64`; energy counters). The words of `order` mean the same there: `cdab` the
  words from the last to the first, `badc` the bytes of each word, `dcba` both. The guide says that a counter beyond 2^53 loses its last digits.
- Guide page: the first real device, reading only: what to ask the manual, how to compare, what to do when a
  value is wrong.

**Done when:** check.sh is clean; the guide test runs the page against the simulator; a plant with a wrong order
on purpose is corrected with the output of `--raw` alone; push.

**Out of scope:** scanning a device for addresses; writing anything to it.
