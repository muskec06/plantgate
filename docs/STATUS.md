# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-14/01-words
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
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
| 14 | Maintenance by use and time | planned |

## Steps of phase 14

| Step | Status | Commit |
| --- | --- | --- |
| [01-words](steps/phase-14/01-words.md) — what has to be done on a machine and how often, in the plant | pending | |
| [02-counted](steps/phase-14/02-counted.md) — how much is used up; an entry when it was done; command | pending | |
| [03-page](steps/phase-14/03-page.md) — page, faceplate, entering, reports, tool for agents | pending | |
| [04-phase-end](steps/phase-14/04-phase-end.md) — a year by hand, report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104, IEC 61850 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-13/05-phase-end — done (aada6ac)
- What exists: a month of the factory by hand in `crates/stationowl-cli/tests/report.rs`; `scripts/load-test.py --closing` (a gigabyte of yesterday from `crates/stationowl-runtime/examples/day.rs`, closed while the server scans).
- Next step will use: the candidates in docs/reports/2027-01-02-phase-13-phase-end.md.
- Run: `python3 scripts/load-test.py --closing` (two minutes)
- Decision: D-127.
- Open: a curve over a day of a gigabyte takes 0.6 s; no midnight was waited for, the day before is closed at the start instead.

### phase-13/04-read — done (d039c34)
- What exists: `stationowl_runtime::report::{sheet, list, Sheet}` with `text` and `csv`; `stationowl report <path> --data <folder> [NAME] [--of DATE] [--csv]`; `/api/reports` (`name`, `at`, `format`, `all`); tool `running_report`; `#/reports?name=DAILY&at=2027-01-02` (`web/src/reports.ts`) with a style for A4 paper.
- Next step will use: `crates/stationowl-cli/tests/report.rs`: `live` writes two days as a server would, in under a second.
- Run: `cargo test -p stationowl-cli --test report && ONLY=reports node scripts/browser-test.js <folder>`
- Decision: a report shows what the plant and its days say now; energy is that of the same hours; without a date it is the last one that is over.

### phase-13/03-written — done (2ce245f)
- What exists: `stationowl_runtime::days`: `Days::{open, look, go_on, needs}` in the `Runtime`, `read(folder, from, to) -> Kept{days, names}`, `span`, `check`; `figures-YYYY-MM.log`; `History::hold`; `history --check`, `backup` and `restore` know it.
- Next step will use: `days::read` and `Figures::add` for a month; `energy::report`; `Plant::reports`.
- Run: `cargo test -p stationowl-runtime --test days && cargo test -p stationowl-cli --test days`
- Decision: D-126: a day is read from the files after its end, so nothing is counted live.
- Open: one day of 5,000 measures takes about 150 kB, a year 55 MB; whether scans are late while such a day is closed is measured in 05.

## Tried and rejected
(none yet)
