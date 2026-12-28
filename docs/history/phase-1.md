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

### 03-resolve-and-check — done (8e9ff69)
- What exists: `template`, `use … x N`, `set`; `Outcome.origins` (source place of every element);
  `lang/check.rs` (P1006, P1009–P1012), `lang/codes.rs` (`explain`); `plantgate_core::lists`
  (`tags`, `alarms` → `Table::to_text/to_csv`); CLI check, stats, tags, alarms, explain.
- Next step will use: `plantgate check|stats <path>`; `stats` prints `name: value` lines that a
  script can read (`source lines`, `units`, `equipment`, `tags`, `alarms`).
- Run: `cargo run -q -p plantgate-cli -- check tests/golden/resolve/ok/templates.plant`
- Decision: D-022 `set`, D-023 one diagnostic per place. The 10 × 35 plant (3150 tags) is
  tested to stay under 1 s in a debug build (tests/scale.rs).

### 04-example-plants — done (087c567)
- What exists: `examples/{hydraulic-unit,solar-small,pump-station}/plant.plant`, all clean;
  `scripts/readme-numbers.py` (`--check` runs in check.sh); CI checks every example.
- Next step will use: the examples as the plants phase 1 has to simulate.
- Run: `cargo run -q -p plantgate-cli -- stats examples/hydraulic-unit`
- Open: one label holds for the whole name list, so names with different labels need a line each;
  a pump group's duty/standby is only a free property (`mode duty-standby`) without a meaning yet.

### 05-phase-1-plan — done (ddccd78)
- What exists: docs/steps/phase-1/01–06; decisions on time, behaviour and scenarios.
- Next step will use: `Plant.connections`, `Equipment.properties`, the three examples.
- Run: `bash scripts/check.sh`
- Decision: D-024 fixed steps, D-025 behaviour by properties, D-026 `.scenario` files.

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
