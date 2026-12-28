# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-2/02-placement
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-1-phase-end.md
**Completed phases:** 0, 1

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | active |
| 3 | Runtime (collector, tags, alarms, history, stream) | planned |
| 4 | Web UI | planned |
| 5 | Requirements, rules, safe change | planned |
| 6 | Agent tooling | planned |
| 7 | Commands | planned |
| 8 | Release 0.1 | planned |

## Phase 2 — Layout and process screen

| Step | Status | Commit |
| --- | --- | --- |
| [01-screens-and-scene](steps/phase-2/01-screens-and-scene.md) | done | 83c3b45 |
| [02-placement](steps/phase-2/02-placement.md) | pending | |
| [03-routing](steps/phase-2/03-routing.md) | pending | |
| [04-symbols-and-svg](steps/phase-2/04-symbols-and-svg.md) | pending | |
| [05-text-values-hints](steps/phase-2/05-text-values-hints.md) | pending | |
| [06-phase-3-plan](steps/phase-2/06-phase-3-plan.md) | pending | |

## Latest handoff notes

### 01-screens-and-scene — done (83c3b45)
- What exists: `plantgate-layout`: `screens(&Plant) -> Vec<Screen>`; `Screen.content` has
  `values`, `parts` (`Part::{Equipment, Node, Frame, Tile, Table}`) and `links` (`End::{Part,
  Outside}`); `PlantUnit.template`; `plantgate render <path> --text [--screen ID]`.
- Next step will use: `Content` as the input of the placement; `Scene` comes with the places.
- Run: `cargo run -q -p plantgate-cli -- render examples/pump-station --text`
- Decision: a unit drawn whole inside another has no screen of its own; tiles show the values
  with the most alarms, table cells the first measure and the first state.

### 06-phase-2-plan — done (1f92783)
- What exists: docs/steps/phase-2/01–06; decisions on screens, scene and text width.
- Next step will use: `Plant` (units, connections, tags); the model does not yet say which units
  come from the same template: `resolve.rs` `instances()` knows it.
- Run: `bash scripts/check.sh`
- Decision: D-030 screens and placement, D-031 scene, D-032 text width.

### 05-serve-simulation — done (f7c03b1)
- What exists: `plantgate_sim::{Device, Run}` (`Device::all`, `fill`; `Run::moment` = one step of
  a scenario), `plantgate sim --serve [--port-base N] [--speed N]`; check P1018 (range does not
  fit the registers); every tag of every example is read back over Modbus in tests/read_back.rs.
- Next step will use: docs/PROJECT.md §5 "Phase 2".
- Run: `cargo run -q -p plantgate-cli -- sim examples/pump-station --serve`
- Decision: serving binds to 127.0.0.1 only; opening it to a network waits for phase 3.

## Tried and rejected
(none yet)
