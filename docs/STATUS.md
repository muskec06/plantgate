# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-3/06-phase-4-plan
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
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
| [05-load-test](steps/phase-3/05-load-test.md) | done | a49eb67 |
| [06-phase-4-plan](steps/phase-3/06-phase-4-plan.md) | pending | |

## Latest handoff notes

### 05-load-test — done (a49eb67)
- What exists: `scripts/load-test.py` (about 70 s, Linux) → `results/load-test.json`, shown in the
  README by `scripts/readme-numbers.py`; packed history (`record::find`); screens laid out once.
- Next step will use: the addresses of `plantgate-web` (`GET /`), PROJECT.md §5 "Phase 4".
- Run: `python3 scripts/load-test.py`
- Decision: D-043.
- Open: a trend over a whole day of 5,000 tags, half of them changing every second, reads about
  1 GB and takes about 1.3 s (extrapolated once by hand from a tenth of a day); an index or
  hourly files would help, not needed yet.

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

## Tried and rejected
(none yet)
