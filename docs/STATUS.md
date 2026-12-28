# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-3/03-history
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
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
| [01-collector](steps/phase-3/01-collector.md) | done | a76c671 |
| [02-alarms](steps/phase-3/02-alarms.md) | done | 0dbafad |
| [03-history](steps/phase-3/03-history.md) | pending | |
| [04-serve](steps/phase-3/04-serve.md) | pending | |
| [05-load-test](steps/phase-3/05-load-test.md) | pending | |
| [06-phase-4-plan](steps/phase-3/06-phase-4-plan.md) | pending | |

## Latest handoff notes

### 02-alarms — done (0dbafad)
- What exists: `Engine::new(&Plant)`, `evaluate(&[Reading], time) -> Vec<Event>`, `acknowledge`,
  `shelve`, `unshelve`, `replay(&Event)`, `describe`; `Event { time, subject, change, value, by }`;
  `plantgate sim --alarms`, its output is in the golden files of the example scenarios.
- Next step will use: `Event`, `Reading`, `replay`.
- Run: `cargo run -q -p plantgate-cli -- sim examples/hydraulic-unit --scenario examples/hydraulic-unit/pump-fault.scenario --alarms`
- Decision: D-040; a station that does not answer is an event of its own.

### 01-collector — done (a76c671)
- What exists: `plantgate-runtime`: `Store` (`write`, `snapshot`, `changes(after, wait)`),
  `Reading { raw, time, quality }`, `Collector::start(&Plant, &Addresses, &Arc<Store>, period)`,
  `scan_once`; `plantgate read <path> [--device A=B]`.
- Next step will use: `Reading`, `Alarm::is_met`, `Millis`.
- Run: `cargo test -p plantgate-runtime`
- Decision: a refused block is divided until the wrong address is alone; what does not answer
  rests 1 to 30 s.
- Open: Modbus RTU on a serial port needs its own step; a gateway on TCP works with `--device`.

### 06-phase-3-plan — done (9c5c385)
- What exists: docs/steps/phase-3/01–06; decisions on threads, history files and HTTP.
- Next step will use: `Plant.sources`, `plantgate_modbus::{Client, decode, registers}`,
  `plantgate_sim::Device` in tests.
- Run: `bash scripts/check.sh`
- Decision: D-037 threads, D-038 own history files, D-039 own HTTP server on loopback.

## Tried and rejected
(none yet)
