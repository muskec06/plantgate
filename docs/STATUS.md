# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-3/05-load-test
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-3-interim.md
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
| [03-history](steps/phase-3/03-history.md) | done | bfd2b2f |
| [04-serve](steps/phase-3/04-serve.md) | done | 02e0246 |
| [05-load-test](steps/phase-3/05-load-test.md) | pending | |
| [06-phase-4-plan](steps/phase-3/06-phase-4-plan.md) | pending | |

## Latest handoff notes

### 04-serve — done (02e0246)
- What exists: `Runtime::start(plant, &Options)` (`store`, `alarms`, `events(after)`, `act`,
  `load`, `trouble`); crate `plantgate-web`: `serve(Arc<Runtime>, port)`, `http::Server`,
  `json::{Json, flat}`; `plantgate serve <path> [--simulate --data --port --period …]`.
- Next step will use: `/api/status` (scans, late_scans), `/api/events`, `Served`.
- Run: `cargo run -q -p plantgate-cli -- serve examples/hydraulic-unit --simulate --data /tmp/h`
- Decision: D-042; one request per connection; Rust 1.89 is the oldest that works (file lock).

### 03-history — done (bfd2b2f)
- What exists: `History::{open, append}`, `history::{trend, journal, restore}`, `date::{iso, parse,
  day}`; `plantgate history <folder> [tag] [--from --to --points --csv]`.
- Next step will use: `Store::changes`, `Engine`, `History`, `Collector` together in one process.
- Run: `cargo test -p plantgate-runtime --test history`
- Decision: D-041; a damaged file is read up to the damage, whatever is behind it.
- Open: nothing writes history from the command line before 04-serve.

### 02-alarms — done (0dbafad)
- What exists: `Engine::new(&Plant)`, `evaluate(&[Reading], time) -> Vec<Event>`, `acknowledge`,
  `shelve`, `unshelve`, `replay(&Event)`, `describe`; `Event { time, subject, change, value, by }`;
  `plantgate sim --alarms`, its output is in the golden files of the example scenarios.
- Next step will use: `Event`, `Reading`, `replay`.
- Run: `cargo run -q -p plantgate-cli -- sim examples/hydraulic-unit --scenario examples/hydraulic-unit/pump-fault.scenario --alarms`
- Decision: D-040; a station that does not answer is an event of its own.

## Tried and rejected
(none yet)
