# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-13/01-figures
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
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
| [01-figures](steps/phase-13/01-figures.md) — what a day was like, out of what is recorded | pending | |
| [02-words](steps/phase-13/02-words.md) — which reports there are, in the plant | pending | |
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

### phase-12/06-phase-end — done (7af2442)
- What exists: docs/reports/2027-01-02-phase-12-phase-end.md with what could come next; `a_week_is_what_one_calculates_by_hand` in `crates/stationowl-runtime/tests/energy.rs`; `Plant::in_language` also for shifts and tariffs.
- Next step will use: phase 13 is planned (D-123): `docs/steps/phase-13/`; `history::{trend, journal}`, `energy::read` and `calendar` are what 01 starts from.
- Run: `cargo test -p stationowl-runtime --test energy`
- Open: no real meter was read; the simulator's loads are constant, so a simulated week is flat.

### phase-12/05-page — done (f4d2432)
- What exists: `#/energy?span=day&at=2027-01-02&split=shift&of=LV/F1/Q` (`web/src/energy.ts`, bars in `bars.ts`), a link in the bar where the plant has a meter and the server keeps history; `/api/energy?span=day|week|month|year&at=DATE` with `at`, `before`, `after`, `periods`, `length` of a group; `stationowl_energy::report::Window`.
- Next step will use: `Ledger` and `report` for a simulated week.
- Run: `ONLY=energy node scripts/browser-test.js <folder>`
- Decision: the span gives the division (day: hours, week and month: days, year: months); times are those of the plant, not of the computer; a hatched place was not seen whole; a colour belongs to a shift, also where others are missing.
- Open: an hour that comes twice in autumn stands in one place of the bars; the CSV has both.

### phase-12/04-report — done (289c818)
- What exists: `stationowl energy <path> --data <folder> [--by day,shift] [--of IDS] [--from --to] [--csv]`; `GET /api/energy` (JSON, `format=csv`, `format=text`); tool `running_energy` of `mcp`. `stationowl_energy::tree::tree(&plant)` (points, zones, `lines()`), `stationowl_energy::report::{report, Report}`, `stationowl_runtime::energy::report(folder, plant, &Question, now)`.
- Next step will use: `/api/energy`: `lines` (depth, id, label, after, origin), `groups` (time, period, label, `sums` in the order of the lines: taken, given, reactive, known 0..1, unsure, restarts); `shifts`, `tariffs` say what can be asked.
- Run: `cargo test -p stationowl-energy --test report`
- Decision: D-122. The plant is named, not only the folder: what hangs on what stands in the plant.
- Open: of two counters on one equipment that count the same, the first one counts; the rest of a zone holds the losses too.

## Tried and rejected
(none yet)
