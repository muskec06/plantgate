# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-12/04-report
**Report counter:** 3 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2027-01-02-phase-11-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11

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
| 12 | Energy: how much, where and when | in progress |

## Steps of phase 12

| Step | Status | Commit |
| --- | --- | --- |
| [01-amounts](steps/phase-12/01-amounts.md) — kWh from counters or power, with gaps told | done | 959a7aa |
| [02-calendar](steps/phase-12/02-calendar.md) — local time, shifts and tariffs in the plant | done | c58456d |
| [03-kept](steps/phase-12/03-kept.md) — quarter hours on disk, longer than `--keep` | done | this push |
| [04-report](steps/phase-12/04-report.md) — `stationowl energy`, API, tool for agents | pending | |
| [05-page](steps/phase-12/05-page.md) — bars, table and CSV in the browser | pending | |
| [06-phase-end](steps/phase-12/06-phase-end.md) — report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104, IEC 61850 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-12/03-kept — done (this push)
- What exists: `stationowl_runtime::energy`: `Ledger` counts in the watcher and writes `energy-2027-01.log` (one a month) and `energy.state`; `read(folder, from, to)` gives `Kept { until, tags: id -> [(slot, Amount)] }`, the quarter that is not over included; `check(folder)`. The chain of files moved from `history.rs` to `chain.rs` (`Series`: `DAYS`, `MONTHS`). Backup, restore and `history --check` know them.
- Next step will use: `energy::read`, `stationowl_energy::{sources, sum}`.
- Run: `cargo test -p stationowl-runtime --test energy`; its ignored test measures the size: a year of 50 meters takes 12 MB and is read in 0.2 s.
- Decision: D-121.
- Open: a crash loses up to a minute of a power without a counter, told as not seen; the program needs a folder (`--data`) to keep anything.

### phase-12/02-calendar — done (c58456d)
- What exists: `time utc +01:00 summer eu`, `shift`, `tariff` and `given` in the language; `stationowl_core::model::calendar`: `Clock::{local, start}`, `period_at(periods, day, minute)` gives the period and the day it belongs to, `date`, `day_number`; `Plant::{clock, shifts, tariffs}`, `Measure::given`, `Source::given`.
- Next step will use: nothing of it; 04 divides by it. `clock` is `None` for days in UTC.
- Run: `cargo test -p stationowl-core --test calendar`
- Decision: D-120. `date.rs` of the runtime takes its days from the calendar now.
- Open: the template `energy-meter` has no counter of what is given: it would stand empty on most feeders.

### phase-12/01-amounts — done (959a7aa)
- What exists: `crates/stationowl-energy`: `sources(&plant)` (which tags tell of energy), `Source::meter(longest)`, `Meter::read(time, Option<value * factor>)`, `Meter::take(until)` gives closed quarter hours `(start, Amount)`; `sum(slots, from, to)` gives a `Total` with `forward`, `back`, `unsure`, `known()`, `restarts`; `share(active, reactive)`.
- Next step will use: nothing of it; 03 feeds the meters from the store. To go on after a restart, read the last value once more with its old time: then it is a gap.
- Run: `cargo test -p stationowl-energy`
- Decision: D-119.
- Open: of a counter without a known power one wrong high reading counts; a counter with large steps puts a whole step into one quarter; a second counter for given energy needs a word (02).

## Tried and rejected
(none yet)
