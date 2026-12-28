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

### 04-modbus — done (a625b1c)
- What exists: `plantgate-modbus`: `Server::start(addr, Stations)`, `update(|stations| …)`,
  `Image::{set, set_bit}`, `Client::{connect, read}`, `encode/decode/registers` for values,
  `Area::from_word`.
- Next step will use: `Server`, `Image`, `encode` with `Plant.sources` and `Simulation::value`.
- Run: `cargo test -p plantgate-modbus`
- Decision: D-028 reading only, D-029 saturate and refuse.

### 05-serve-simulation — done (f7c03b1)
- What exists: `plantgate_sim::{Device, Run}` (`Device::all`, `fill`; `Run::moment` = one step of
  a scenario), `plantgate sim --serve [--port-base N] [--speed N]`; check P1018 (range does not
  fit the registers); every tag of every example is read back over Modbus in tests/read_back.rs.
- Next step will use: docs/PROJECT.md §5 "Phase 2".
- Run: `cargo run -q -p plantgate-cli -- sim examples/pump-station --serve`
- Decision: serving binds to 127.0.0.1 only; opening it to a network waits for phase 3.

### 06-phase-2-plan — done (1f92783)
- What exists: docs/steps/phase-2/01–06; decisions on screens, scene and text width.
- Next step will use: `Plant` (units, connections, tags); the model does not yet say which units
  come from the same template: `resolve.rs` `instances()` knows it.
- Run: `bash scripts/check.sh`
- Decision: D-030 screens and placement, D-031 scene, D-032 text width.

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
