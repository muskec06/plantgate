# Phase 2 — Layout and process screen — history

## Steps

| Step | Status | Commit |
| --- | --- | --- |
| [01-screens-and-scene](../steps/phase-2/01-screens-and-scene.md) | done | 83c3b45 |
| [02-placement](../steps/phase-2/02-placement.md) | done | fad5e31 |
| [03-routing](../steps/phase-2/03-routing.md) | done | fad5e31 |
| [04-symbols-and-svg](../steps/phase-2/04-symbols-and-svg.md) | done | 0cba349 |
| [05-text-values-hints](../steps/phase-2/05-text-values-hints.md) | done | 4e505d8 |
| [06-phase-3-plan](../steps/phase-2/06-phase-3-plan.md) | done | 9c5c385 |

## Handoff notes

### 01-screens-and-scene — done (83c3b45)
- What exists: `plantgate-layout`: `screens(&Plant) -> Vec<Screen>`; `Screen.content` has
  `values`, `parts` (`Part::{Equipment, Node, Frame, Tile, Table}`) and `links` (`End::{Part,
  Outside}`); `PlantUnit.template`; `plantgate render <path> --text [--screen ID]`.
- Next step will use: `Content` as the input of the placement; `Scene` comes with the places.
- Run: `cargo run -q -p plantgate-cli -- render examples/pump-station --text`
- Decision: a unit drawn whole inside another has no screen of its own; tiles show the values
  with the most alarms, table cells the first measure and the first state.

### 02-placement — done (fad5e31)
- What exists: `graph::draw(&[Node], &[Edge]) -> Drawing` (columns, order, exact straightening,
  tracks), `build::scene(&Screen) -> Scene` (boxes of all parts, frames, groups side by side).
- Next step will use: `Scene.pipes`, `quality`.
- Run: `cargo run -q -p plantgate-cli -- render examples/hydraulic-unit --quality`
- Decision: D-033; tanks stand in the flow, not at the bottom (one rule for all media).

### 03-routing — done (fad5e31)
- What exists: routes with one track per pipe and gap, `joints::mark` (dots, crossings),
  `quality(&Scene) -> Quality` (faults, crossings, bends), limits per example in tests/layout.rs.
- Next step will use: `Scene` (symbols, bars, frames, tiles, ends, pipes, dots, values, texts).
- Run: `cargo run -q -p plantgate-cli -- render examples/pump-station --text --screen PS`
- Decision: D-034; done in the same commit as step 02, because places and tracks depend on
  each other.

### 04-symbols-and-svg — done (0cba349)
- What exists: `plantgate-svg`: `svg(&Scene, &Live) -> String`, `Live::new(&Plant, |tag| raw)`
  (values, status, tank levels, alarm priority), `shapes(Kind)`; `Alarm::is_met`;
  `plantgate render <path> [--out DIR] [--at S] [--scenario FILE]`.
- Next step will use: `wrap`/`width` in layout/src/text.rs, `Quality.faults`.
- Run: `cargo run -q -p plantgate-cli -- render examples/pump-station --at 600`
- Decision: D-035; pictures were looked at in light and dark, they are not in the repo.

### 05-text-values-hints — done (4e505d8)
- What exists: `Hints { place, order }` on equipment and nodes, `PlantUnit.screen`; width table
  measured against six fonts, labels wrap and are cut with "…" (`Quality.cut`); contrast test;
  docs/images/HPU.svg from scripts/readme-numbers.py, which also checks all example screens.
- Next step will use: docs/PROJECT.md §5 "Phase 3".
- Run: `cargo run -q -p plantgate-cli -- render examples/solar-small --quality`
- Decision: D-036. One browser run found no overlap among 1335 texts of all example screens.

### 06-phase-3-plan — done (9c5c385)
- What exists: docs/steps/phase-3/01–06; decisions on threads, history files and HTTP.
- Next step will use: `Plant.sources`, `plantgate_modbus::{Client, decode, registers}`,
  `plantgate_sim::Device` in tests.
- Run: `bash scripts/check.sh`
- Decision: D-037 threads, D-038 own history files, D-039 own HTTP server on loopback.
