# Phase 3 — Runtime — history

## Steps

| Step | Status | Commit |
| --- | --- | --- |
| [01-collector](../steps/phase-3/01-collector.md) | done | a76c671 |
| [02-alarms](../steps/phase-3/02-alarms.md) | done | 0dbafad |
| [03-history](../steps/phase-3/03-history.md) | done | bfd2b2f |
| [04-serve](../steps/phase-3/04-serve.md) | done | 02e0246 |
| [05-load-test](../steps/phase-3/05-load-test.md) | done | a49eb67 |
| [06-phase-4-plan](../steps/phase-3/06-phase-4-plan.md) | done | 46876bc |

## Handoff notes

### 01-collector — done (a76c671)
- What exists: `plantgate-runtime`: `Store` (`write`, `snapshot`, `changes(after, wait)`),
  `Reading { raw, time, quality }`, `Collector::start(&Plant, &Addresses, &Arc<Store>, period)`,
  `scan_once`; `plantgate read <path> [--device A=B]`.
- Next step will use: `Reading`, `Alarm::is_met`, `Millis`.
- Run: `cargo test -p plantgate-runtime`
- Decision: a refused block is divided until the wrong address is alone; what does not answer
  rests 1 to 30 s.
- Open: Modbus RTU on a serial port needs its own step; a gateway on TCP works with `--device`.

### 02-alarms — done (0dbafad)
- What exists: `Engine::new(&Plant)`, `evaluate(&[Reading], time) -> Vec<Event>`, `acknowledge`,
  `shelve`, `unshelve`, `replay(&Event)`, `describe`; `Event { time, subject, change, value, by }`;
  `plantgate sim --alarms`, its output is in the golden files of the example scenarios.
- Next step will use: `Event`, `Reading`, `replay`.
- Run: `cargo run -q -p plantgate-cli -- sim examples/hydraulic-unit --scenario examples/hydraulic-unit/pump-fault.scenario --alarms`
- Decision: D-040; a station that does not answer is an event of its own.

### 03-history — done (bfd2b2f)
- What exists: `History::{open, append}`, `history::{trend, journal, restore}`, `date::{iso, parse,
  day}`; `plantgate history <folder> [tag] [--from --to --points --csv]`.
- Next step will use: `Store::changes`, `Engine`, `History`, `Collector` together in one process.
- Run: `cargo test -p plantgate-runtime --test history`
- Decision: D-041; a damaged file is read up to the damage, whatever is behind it.
- Open: nothing writes history from the command line before 04-serve.

### 04-serve — done (02e0246)
- What exists: `Runtime::start(plant, &Options)` (`store`, `alarms`, `events(after)`, `act`,
  `load`, `trouble`); crate `plantgate-web`: `serve(Arc<Runtime>, port)`, `http::Server`,
  `json::{Json, flat}`; `plantgate serve <path> [--simulate --data --port --period …]`.
- Next step will use: `/api/status` (scans, late_scans), `/api/events`, `Served`.
- Run: `cargo run -q -p plantgate-cli -- serve examples/hydraulic-unit --simulate --data /tmp/h`
- Decision: D-042; one request per connection; Rust 1.89 is the oldest that works (file lock).

### 05-load-test — done (a49eb67)
- What exists: `scripts/load-test.py` (about 70 s, Linux) → `results/load-test.json`, shown in the
  README by `scripts/readme-numbers.py`; packed history (`record::find`); screens laid out once.
- Next step will use: the addresses of `plantgate-web` (`GET /`), PROJECT.md §5 "Phase 4".
- Run: `python3 scripts/load-test.py`
- Decision: D-043.
- Open: a trend over a whole day of 5,000 tags, half of them changing every second, reads about
  1 GB and takes about 1.3 s (extrapolated once by hand from a tenth of a day); an index or
  hourly files would help, not needed yet.

### 06-phase-4-plan — done (46876bc)
- What exists: docs/steps/phase-4/01–07, phase-end report.
- Next step will use: `plantgate_web::serve`, the addresses under `/api`.
- Run: `bash scripts/check.sh`
- Decision: D-044 (`tsc` alone, `web/dist` committed).
- Open: phase-4/06 asks the user whether the server may listen on a network.
