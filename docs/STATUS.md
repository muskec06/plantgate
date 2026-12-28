# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-1/06-phase-2-plan
**Report counter:** 5 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-1-interim.md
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
| [03-scenarios](steps/phase-1/03-scenarios.md) | done | 26edb00 |
| [04-modbus](steps/phase-1/04-modbus.md) | done | a625b1c |
| [05-serve-simulation](steps/phase-1/05-serve-simulation.md) | done | f7c03b1 |
| [06-phase-2-plan](steps/phase-1/06-phase-2-plan.md) | pending | |

## Latest handoff notes

### 05-serve-simulation — done (f7c03b1)
- What exists: `plantgate_sim::{Device, Run}` (`Device::all`, `fill`; `Run::moment` = one step of
  a scenario), `plantgate sim --serve [--port-base N] [--speed N]`; check P1018 (range does not
  fit the registers); every tag of every example is read back over Modbus in tests/read_back.rs.
- Next step will use: docs/PROJECT.md §5 "Phase 2".
- Run: `cargo run -q -p plantgate-cli -- sim examples/pump-station --serve`
- Decision: serving binds to 127.0.0.1 only; opening it to a network waits for phase 3.

### 04-modbus — done (a625b1c)
- What exists: `plantgate-modbus`: `Server::start(addr, Stations)`, `update(|stations| …)`,
  `Image::{set, set_bit}`, `Client::{connect, read}`, `encode/decode/registers` for values,
  `Area::from_word`.
- Next step will use: `Server`, `Image`, `encode` with `Plant.sources` and `Simulation::value`.
- Run: `cargo test -p plantgate-modbus`
- Decision: D-028 reading only, D-029 saturate and refuse.

### 03-scenarios — done (26edb00)
- What exists: `lang/scenario.rs` (`parse(&Files, &Plant) -> Scenario`, `Action`, `Expectation`),
  `plantgate_sim::run(&mut Simulation, &Scenario, tags, every) -> Report`, `plantgate sim`;
  one scenario per example, golden outputs in tests/golden/sim/; `Tag::show(raw)`.
- Next step will use: nothing of this; the Modbus crate stands alone (`ValueType`, `Address`).
- Run: `cargo run -q -p plantgate-cli -- sim examples/solar-small --scenario examples/solar-small/cloud-and-trip.scenario`
- Decision: a time comes first (`at 60 s expect …`), and `from … to … expect|reach` replaces the
  sketched `expect … at`; `==` on a measure compares to the last shown digit.

## Tried and rejected
(none yet)
