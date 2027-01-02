# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-13/03-written
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2027-01-02-phase-12-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12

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
| 13 | Reports of a day and a month | in progress |

## Steps of phase 13

| Step | Status | Commit |
| --- | --- | --- |
| [01-figures](steps/phase-13/01-figures.md) — what a day was like, out of what is recorded | done | f9ded03 |
| [02-words](steps/phase-13/02-words.md) — which reports there are, in the plant | done | this push |
| [03-written](steps/phase-13/03-written.md) — the server closes each day and keeps it | pending | |
| [04-read](steps/phase-13/04-read.md) — page, paper, command, API, tool for agents | pending | |
| [05-phase-end](steps/phase-13/05-phase-end.md) — a month by hand, report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104, IEC 61850 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-13/02-words — done (this push)
- What exists: `report DAILY "Daily report" each day [of UNITS] [values MEASURES]`; `model::report::{Report, Each}`, `Report::holds(id)`, `Plant::reports`; in the printed plant, `plan` and both languages.
- Next step will use: nothing of it; 04 draws one report for each of these lines.
- Run: `cargo test -p stationowl-core`
- Decision: D-125.

### phase-13/01-figures — done (f9ded03)
- What exists: crate `stationowl-figures` (`Watch`: `tags`, `value`, `raised`, `lost`, `stop`, `start`, `cut`; `Figures` with `add`, `Measure::mean`, `State::values`, `Alarm`, `Outage`); `stationowl_runtime::figures::read(folder, plant, &moments)`, one `Figures` between each two moments.
- Next step will use: `calendar::Clock::start` for the moments; `Plant::{shifts, tariffs}` and their statements as pattern for the new words.
- Run: `cargo test -p stationowl-figures && cargo test -p stationowl-runtime --test figures`
- Decision: D-124.
- Open: half an hour of 5,000 tags, half of them changing each second, is read in 0.33 s, so such a day takes about 16 s: 03 should feed a `Watch` while it runs and read the files only after a start. A tag that the plant no longer has is left out, and a server that ends in silence loses up to ten minutes; feeding it live settles both.

### phase-12/06-phase-end — done (7af2442)
- What exists: docs/reports/2027-01-02-phase-12-phase-end.md with what could come next; `a_week_is_what_one_calculates_by_hand` in `crates/stationowl-runtime/tests/energy.rs`; `Plant::in_language` also for shifts and tariffs.
- Next step will use: phase 13 is planned (D-123): `docs/steps/phase-13/`; `history::{trend, journal}`, `energy::read` and `calendar` are what 01 starts from.
- Run: `cargo test -p stationowl-runtime --test energy`
- Open: no real meter was read; the simulator's loads are constant, so a simulated week is flat.

## Tried and rejected
(none yet)
