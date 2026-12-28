# Phase 1 — Simulator — history

## Steps

| Step | Status | Commit |
| --- | --- | --- |
| [01-fluid-network](../steps/phase-1/01-fluid-network.md) | done | 1895b21 |
| [02-behaviour](../steps/phase-1/02-behaviour.md) | done | a8b948f |
| [03-scenarios](../steps/phase-1/03-scenarios.md) | done | 26edb00 |
| [04-modbus](../steps/phase-1/04-modbus.md) | done | a625b1c |
| [05-serve-simulation](../steps/phase-1/05-serve-simulation.md) | done | f7c03b1 |
| [06-phase-2-plan](../steps/phase-1/06-phase-2-plan.md) | done | 1f92783 |

## Handoff notes

### 01-fluid-network — done (1895b21)
- What exists: `plantgate-sim`: `Simulation::new(&plant)`, `step/run`, `act(id, Action)`,
  `value(&Id) -> Option<f64>`, `volume()`; `network.rs` (points, links, implicit step with pump,
  accumulator and tank regions, matrix kept while regions stay), `params.rs` (units, properties).
- Next step will use: `Network::set_active/flow/pressure/level`; pressure, level and flow
  measures have values, everything else is `None` so far.
- Run: `cargo test -p plantgate-sim`
- Open: `Simulation::value` looks the tag up by a list scan; index it before large plants run.

### 02-behaviour — done (a8b948f)
- What exists: `Simulation::{act, hold, release, value, state, resting}`; `machine.rs` (one
  `Machine` per equipment, state words), `control.rs` (`control/start/stop/mode`), `heat.rs`
  (tanks, coolers), `power.rs` (inverters to grid); `Action::{Start, Stop, Open, Close, Trip,
  Reset, Auto}`; core check P1017 and `control` resolved to a full id.
- Next step will use: `act`, `hold`, `release`, `value`, `state`, `time`.
- Run: `cargo test -p plantgate-sim --test behaviour`
- Decision: D-027 states by value name.
- Open: N1, F, G1 and TA rest at the middle of their range; a turbine kind may come with phase 5.

### 03-scenarios — done (26edb00)
- What exists: `lang/scenario.rs` (`parse(&Files, &Plant) -> Scenario`, `Action`, `Expectation`),
  `plantgate_sim::run(&mut Simulation, &Scenario, tags, every) -> Report`, `plantgate sim`;
  one scenario per example, golden outputs in tests/golden/sim/; `Tag::show(raw)`.
- Next step will use: nothing of this; the Modbus crate stands alone (`ValueType`, `Address`).
- Run: `cargo run -q -p plantgate-cli -- sim examples/solar-small --scenario examples/solar-small/cloud-and-trip.scenario`
- Decision: a time comes first (`at 60 s expect …`), and `from … to … expect|reach` replaces the
  sketched `expect … at`; `==` on a measure compares to the last shown digit.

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
