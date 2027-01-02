# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** none: the user chooses the next phase (candidates in the last report)
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2027-01-02-phase-14-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | done |
| 4 | Web UI | done |
| 5 | Requirements, rules, safe change | done |
| 6 | Agent tooling | done |
| 7 | Commands | done, simulator only |
| 8 | Release 0.1 | ready; publishing waits for the user |
| 9 | More devices (word order, MQTT) and photos | done |
| 10 | Manners of real devices, TLS for MQTT | done |
| 11 | Electrical and factory devices | done |
| 12 | Energy: how much, where and when | done |
| 13 | Reports of a day and a month | done |
| 14 | Maintenance by use and time | done |

## Steps

No phase is open. The tables of finished phases are in `docs/history/`.

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104, IEC 61850 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-14/04-phase-end — done (this push)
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

## Tried and rejected
(none yet)
