# Phase 0 / 05 — Phase 1 plan

**Goal:** Close phase 0 and plan phase 1 (Simulator) as step files.

**To do**
- Write docs/steps/phase-1/ step files from docs/PROJECT.md §5 "Phase 1 — Simulator": each
  step fits one session and has Goal, To do, Done when and Out of scope. Expected steps:
  behaviour model per equipment kind, scenarios, own Modbus TCP framing and server,
  `plantgate sim`, a test that reads the simulated plant back over Modbus, phase 2 plan.
- Decide and record (DECISIONS.md): how simulated time runs (stepped in tests, real time when
  served), and how behaviour is said in the model without turning it into a programming language.
- Update PROJECT.md where phase 0 changed the plan.
- Move phase 0's step table and older handoff notes to docs/history/phase-0.md; set up the
  phase 1 table in STATUS.md; update "Current phase" in CLAUDE.md.
- Phase-end report: docs/reports/<date>-phase-0-phase-end.md (docs/reports/TEMPLATE.md).

**Done when:** STATUS.md names phase-1/01 as the next step; check.sh is clean; push.

**Out of scope:** Any simulator code.
