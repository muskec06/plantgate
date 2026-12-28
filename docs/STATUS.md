# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-1/03-scenarios
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-0-phase-end.md
**Completed phases:** 0

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | active |
| 2 | Layout and process screen | planned |
| 3 | Runtime (collector, tags, alarms, history, stream) | planned |
| 4 | Web UI | planned |
| 5 | Requirements, rules, safe change | planned |
| 6 | Agent tooling | planned |
| 7 | Commands | planned |
| 8 | Release 0.1 | planned |

## Phase 1 — Simulator

| Step | Status | Commit |
| --- | --- | --- |
| [01-fluid-network](steps/phase-1/01-fluid-network.md) | done | 1895b21 |
| [02-behaviour](steps/phase-1/02-behaviour.md) | done | a8b948f |
| [03-scenarios](steps/phase-1/03-scenarios.md) | pending | |
| [04-modbus](steps/phase-1/04-modbus.md) | pending | |
| [05-serve-simulation](steps/phase-1/05-serve-simulation.md) | pending | |
| [06-phase-2-plan](steps/phase-1/06-phase-2-plan.md) | pending | |

## Latest handoff notes

### 02-behaviour — done (a8b948f)
- What exists: `Simulation::{act, hold, release, value, state, resting}`; `machine.rs` (one
  `Machine` per equipment, state words), `control.rs` (`control/start/stop/mode`), `heat.rs`
  (tanks, coolers), `power.rs` (inverters to grid); `Action::{Start, Stop, Open, Close, Trip,
  Reset, Auto}`; core check P1017 and `control` resolved to a full id.
- Next step will use: `act`, `hold`, `release`, `value`, `state`, `time`.
- Run: `cargo test -p plantgate-sim --test behaviour`
- Decision: D-027 states by value name.
- Open: N1, F, G1 and TA rest at the middle of their range; a turbine kind may come with phase 5.

### 01-fluid-network — done (1895b21)
- What exists: `plantgate-sim`: `Simulation::new(&plant)`, `step/run`, `act(id, Action)`,
  `value(&Id) -> Option<f64>`, `volume()`; `network.rs` (points, links, implicit step with pump,
  accumulator and tank regions, matrix kept while regions stay), `params.rs` (units, properties).
- Next step will use: `Network::set_active/flow/pressure/level`; pressure, level and flow
  measures have values, everything else is `None` so far.
- Run: `cargo test -p plantgate-sim`
- Open: `Simulation::value` looks the tag up by a list scan; index it before large plants run.

### 05-phase-1-plan — done (ddccd78)
- What exists: docs/steps/phase-1/01–06; decisions on time, behaviour and scenarios.
- Next step will use: `Plant.connections`, `Equipment.properties`, the three examples.
- Run: `bash scripts/check.sh`
- Decision: D-024 fixed steps, D-025 behaviour by properties, D-026 `.scenario` files.

## Tried and rejected
(none yet)
