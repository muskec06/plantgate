# Phase 1 / 03 — Scenarios

**Goal:** A short text says what goes wrong and what must follow, and one command runs it.

**To do**
- `.scenario` files next to the plant, one event per line (D-026): `at 30 s trip HPU/P1`,
  `stop`, `start`, `reset`, `open`, `close`, `at 40 s set PV/G1 200 W/m2` (hold a value) and
  `release`, `expect HPU/PT1 > 120 bar at 60 s`, `run 120 s`. Same lexer and diagnostics as
  `.plant`, codes `P2xxx`; names are checked against the plant.
- `plantgate sim <path> [--scenario FILE] [--for N] [--tags IDS] [--every N] [--csv]`: a table of
  values over time, then one summary line; exit code 1 when an `expect` fails.
- One scenario per example (pump fault, cloud and breaker trip, burst of demand) and golden
  outputs; the examples' scenarios run in check.sh.
- docs/LANGUAGE.md: a "Scenarios" section.

**Done when:** check.sh is clean; every example has a scenario whose expectations pass, and a
failing one is reported with file, line, expected and actual value; push.

**Out of scope:** Alarm states with delay and deadband (phase 3 brings the engine), loops,
conditions or variables in scenarios.
