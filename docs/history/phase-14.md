# Phase 14: step table and handoff notes

| Step | Status | Commit |
| --- | --- | --- |
| [01-words](../steps/phase-14/01-words.md) — what has to be done on a machine and how often, in the plant | done | 2dbb511 |
| [02-counted](../steps/phase-14/02-counted.md) — how much is used up; an entry when it was done; command | done | f9777b0 |
| [03-page](../steps/phase-14/03-page.md) — page, faceplate, entering, reports, tool for agents | done | f36f007 |
| [04-phase-end](../steps/phase-14/04-phase-end.md) — a year by hand, report, what comes next | done | 09cac26 |

### phase-14/04-phase-end — done (09cac26)
- What exists: `crates/stationowl-runtime/examples/year.rs` (`write(plant, data, now)`: a year of closed days that can be calculated); `crates/stationowl-cli/tests/year.rs`; `scripts/load-test.py --year` → `results/year-test.json`; `days::read_file` copies only the wanted tags.
- Next step will use: whatever the user chooses; candidates in the last report.
- Run: `cargo test -p stationowl-cli --test year && python3 scripts/load-test.py --year`
- Decision: none.
- Open: a server with services keeps the closed days in memory (60 MB for a year of 416 services) and reports read them all (0.6 s); sums of closed months would end that.

### phase-14/03-page — done (f36f007)
- What exists: `#/maintenance?of=ID` (`web/src/maintenance.ts`: `maintenanceView`, `servicesOf`, `countDue`); `GET /api/services`, `POST /api/services/{done,take-back}` (`crates/stationowl-web/src/services.rs`); `Runtime::{services, served, taken_back}`; `services::{Shelf, between}`; `Sheet::{services, due}`; tool `running_services`; guide page 11.
- Next step will use: `live` in `crates/stationowl-cli/tests/service.rs` as pattern for a year; `services::between` for its reports.
- Run: `cargo test -p stationowl-cli --test service && ONLY=maintenance node scripts/browser-test.js <folder>`
- Decision: D-131. Corrected from 02: a counter that was first read after the service was done says "at least".
- Open: a report reads every closed day when the plant has services; 04 measures it over years.

### phase-14/02-counted — done (f9777b0)
- What exists: crate `stationowl-service` (`standing`, `order`, `Standing`, `Used`, `State`; no clock, no disk); `stationowl_runtime::services::{all, counters, enter, take_back, read, entries, table, csv}`; `revisions::lines`; `days::read_some`; `stationowl service <path> --data <folder> [ID] [--done|--take-back N] --by NAME`; `history --check`, `backup`, `restore` know `services.log`.
- Next step will use: `services::all(folder, plant, &counters, now)`: a server can give the `Counters` from its live values and need not read the history.
- Run: `cargo test -p stationowl-service && cargo test -p stationowl-cli --test service`
- Decision: D-130.

### phase-14/01-words — done (2dbb511)
- What exists: `service GREASE "Grease the bearings" on P1 every 2000 h or 5000 starts or 6 months [soon 10 %]`; `model::service::{Service, Every, Interval, Counted}`, `Plant::services`; `set P1/GREASE every 500 h`; P1031, P1032; three services in `factory-supply`.
- Next step will use: `Every::of`: `Counted{tag, value}` is a measure of hours (`None`) or a state and the position of the value that counts; `days::read`, `span` and `Figures` for the sums.
- Run: `cargo test -p stationowl-core`
- Decision: D-129.
