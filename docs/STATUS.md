# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-2/05-text-values-hints
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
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
| [05-text-values-hints](steps/phase-2/05-text-values-hints.md) | pending | |
| [06-phase-3-plan](steps/phase-2/06-phase-3-plan.md) | pending | |

## Latest handoff notes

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

### 02-placement — done (fad5e31)
- What exists: `graph::draw(&[Node], &[Edge]) -> Drawing` (columns, order, exact straightening,
  tracks), `build::scene(&Screen) -> Scene` (boxes of all parts, frames, groups side by side).
- Next step will use: `Scene.pipes`, `quality`.
- Run: `cargo run -q -p plantgate-cli -- render examples/hydraulic-unit --quality`
- Decision: D-033; tanks stand in the flow, not at the bottom (one rule for all media).

## Tried and rejected
(none yet)
