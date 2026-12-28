# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-3/01-collector
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-2-phase-end.md
**Completed phases:** 0, 1, 2

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | active |
| 4 | Web UI | planned |
| 5 | Requirements, rules, safe change | planned |
| 6 | Agent tooling | planned |
| 7 | Commands | planned |
| 8 | Release 0.1 | planned |

## Phase 3 — Runtime

| Step | Status | Commit |
| --- | --- | --- |
| [01-collector](steps/phase-3/01-collector.md) | pending | |
| [02-alarms](steps/phase-3/02-alarms.md) | pending | |
| [03-history](steps/phase-3/03-history.md) | pending | |
| [04-serve](steps/phase-3/04-serve.md) | pending | |
| [05-load-test](steps/phase-3/05-load-test.md) | pending | |
| [06-phase-4-plan](steps/phase-3/06-phase-4-plan.md) | pending | |

## Latest handoff notes

### 06-phase-3-plan — done (9c5c385)
- What exists: docs/steps/phase-3/01–06; decisions on threads, history files and HTTP.
- Next step will use: `Plant.sources`, `plantgate_modbus::{Client, decode, registers}`,
  `plantgate_sim::Device` in tests.
- Run: `bash scripts/check.sh`
- Decision: D-037 threads, D-038 own history files, D-039 own HTTP server on loopback.

### 05-text-values-hints — done (4e505d8)
- What exists: `Hints { place, order }` on equipment and nodes, `PlantUnit.screen`; width table
  measured against six fonts, labels wrap and are cut with "…" (`Quality.cut`); contrast test;
  docs/images/HPU.svg from scripts/readme-numbers.py, which also checks all example screens.
- Next step will use: docs/PROJECT.md §5 "Phase 3".
- Run: `cargo run -q -p plantgate-cli -- render examples/solar-small --quality`
- Decision: D-036. One browser run found no overlap among 1335 texts of all example screens.

### 04-symbols-and-svg — done (0cba349)
- What exists: `plantgate-svg`: `svg(&Scene, &Live) -> String`, `Live::new(&Plant, |tag| raw)`
  (values, status, tank levels, alarm priority), `shapes(Kind)`; `Alarm::is_met`;
  `plantgate render <path> [--out DIR] [--at S] [--scenario FILE]`.
- Next step will use: `wrap`/`width` in layout/src/text.rs, `Quality.faults`.
- Run: `cargo run -q -p plantgate-cli -- render examples/pump-station --at 600`
- Decision: D-035; pictures were looked at in light and dark, they are not in the repo.

## Tried and rejected
(none yet)
