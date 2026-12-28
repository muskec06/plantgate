# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-2/06-phase-3-plan
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-2-interim.md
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
| [02-placement](steps/phase-2/02-placement.md) | done | fad5e31 |
| [03-routing](steps/phase-2/03-routing.md) | done | fad5e31 |
| [04-symbols-and-svg](steps/phase-2/04-symbols-and-svg.md) | done | 0cba349 |
| [05-text-values-hints](steps/phase-2/05-text-values-hints.md) | done | 4e505d8 |
| [06-phase-3-plan](steps/phase-2/06-phase-3-plan.md) | pending | |

## Latest handoff notes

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

### 03-routing — done (fad5e31)
- What exists: routes with one track per pipe and gap, `joints::mark` (dots, crossings),
  `quality(&Scene) -> Quality` (faults, crossings, bends), limits per example in tests/layout.rs.
- Next step will use: `Scene` (symbols, bars, frames, tiles, ends, pipes, dots, values, texts).
- Run: `cargo run -q -p plantgate-cli -- render examples/pump-station --text --screen PS`
- Decision: D-034; done in the same commit as step 02, because places and tracks depend on
  each other.

## Tried and rejected
(none yet)
