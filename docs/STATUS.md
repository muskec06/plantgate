# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-14/03-page
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2027-01-02-phase-13-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13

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
| 14 | Maintenance by use and time | in progress |

## Steps of phase 14

| Step | Status | Commit |
| --- | --- | --- |
| [01-words](steps/phase-14/01-words.md) — what has to be done on a machine and how often, in the plant | done | 2dbb511 |
| [02-counted](steps/phase-14/02-counted.md) — how much is used up; an entry when it was done; command | done | this push |
| [03-page](steps/phase-14/03-page.md) — page, faceplate, entering, reports, tool for agents | pending | |
| [04-phase-end](steps/phase-14/04-phase-end.md) — a year by hand, report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104, IEC 61850 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-14/02-counted — done (this push)
- What exists: crate `stationowl-service` (`standing`, `order`, `Standing`, `Used`, `State`; no clock, no disk); `stationowl_runtime::services::{all, counters, enter, take_back, read, entries, table, csv}`; `revisions::lines`; `days::read_some`; `stationowl service <path> --data <folder> [ID] [--done|--take-back N] --by NAME`; `history --check`, `backup`, `restore` know `services.log`.
- Next step will use: `services::all(folder, plant, &counters, now)`: a server can give the `Counters` from its live values and need not read the history.
- Run: `cargo test -p stationowl-service && cargo test -p stationowl-cli --test service`
- Decision: D-130.
- Open: `all` reads every closed day; for a page that is asked often the sums should be kept until a day is closed or an entry comes.

### phase-14/01-words — done (2dbb511)
- What exists: `service GREASE "Grease the bearings" on P1 every 2000 h or 5000 starts or 6 months [soon 10 %]`; `model::service::{Service, Every, Interval, Counted}`, `Plant::services`; `set P1/GREASE every 500 h`; P1031, P1032; three services in `factory-supply`.
- Next step will use: `Every::of`: `Counted{tag, value}` is a measure of hours (`None`) or a state and the position of the value that counts; `days::read`, `span` and `Figures` for the sums.
- Run: `cargo test -p stationowl-core`
- Decision: D-129.

### phase-13/05-phase-end — done (aada6ac)
- What exists: a month of the factory by hand in `crates/stationowl-cli/tests/report.rs`; `scripts/load-test.py --closing` (a gigabyte of yesterday from `crates/stationowl-runtime/examples/day.rs`, closed while the server scans).
- Next step will use: the candidates in docs/reports/2027-01-02-phase-13-phase-end.md.
- Run: `python3 scripts/load-test.py --closing` (two minutes)
- Decision: D-127.
- Open: a curve over a day of a gigabyte takes 0.6 s; no midnight was waited for, the day before is closed at the start instead.

## Tried and rejected
(none yet)
