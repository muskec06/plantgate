# Phase 12: handoff notes

### phase-12/01-amounts — done (959a7aa)
- What exists: `crates/stationowl-energy`: `sources(&plant)` (which tags tell of energy), `Source::meter(longest)`, `Meter::read(time, Option<value * factor>)`, `Meter::take(until)` gives closed quarter hours `(start, Amount)`; `sum(slots, from, to)` gives a `Total` with `forward`, `back`, `unsure`, `known()`, `restarts`; `share(active, reactive)`.
- Next step will use: nothing of it; 03 feeds the meters from the store. To go on after a restart, read the last value once more with its old time: then it is a gap.
- Run: `cargo test -p stationowl-energy`
- Decision: D-119.
- Open: of a counter without a known power one wrong high reading counts; a counter with large steps puts a whole step into one quarter; a second counter for given energy needs a word (02).

### phase-12/02-calendar — done (c58456d)
- What exists: `time utc +01:00 summer eu`, `shift`, `tariff` and `given` in the language; `stationowl_core::model::calendar`: `Clock::{local, start}`, `period_at(periods, day, minute)` gives the period and the day it belongs to, `date`, `day_number`; `Plant::{clock, shifts, tariffs}`, `Measure::given`, `Source::given`.
- Next step will use: nothing of it; 04 divides by it. `clock` is `None` for days in UTC.
- Run: `cargo test -p stationowl-core --test calendar`
- Decision: D-120. `date.rs` of the runtime takes its days from the calendar now.
- Open: the template `energy-meter` has no counter of what is given: it would stand empty on most feeders.

### phase-12/03-kept — done (99e0032)
- What exists: `stationowl_runtime::energy`: `Ledger` counts in the watcher and writes `energy-2027-01.log` (one a month) and `energy.state`; `read(folder, from, to)` gives `Kept { until, tags: id -> [(slot, Amount)] }`, the quarter that is not over included; `check(folder)`. The chain of files moved from `history.rs` to `chain.rs` (`Series`: `DAYS`, `MONTHS`). Backup, restore and `history --check` know them.
- Next step will use: `energy::read`, `stationowl_energy::{sources, sum}`.
- Run: `cargo test -p stationowl-runtime --test energy`; its ignored test measures the size: a year of 50 meters takes 12 MB and is read in 0.2 s.
- Decision: D-121.
- Open: a crash loses up to a minute of a power without a counter, told as not seen; the program needs a folder (`--data`) to keep anything.

## Steps of phase 12

| Step | Status | Commit |
| --- | --- | --- |
| [01-amounts](../steps/phase-12/01-amounts.md) — kWh from counters or power, with gaps told | done | 959a7aa |
| [02-calendar](../steps/phase-12/02-calendar.md) — local time, shifts and tariffs in the plant | done | c58456d |
| [03-kept](../steps/phase-12/03-kept.md) — quarter hours on disk, longer than `--keep` | done | 99e0032 |
| [04-report](../steps/phase-12/04-report.md) — `stationowl energy`, API, tool for agents | done | 289c818 |
| [05-page](../steps/phase-12/05-page.md) — bars, table and CSV in the browser | done | f4d2432 |
| [06-phase-end](../steps/phase-12/06-phase-end.md) — report, what comes next | done | 7af2442 |

### phase-12/04-report — done (289c818)
- What exists: `stationowl energy <path> --data <folder> [--by day,shift] [--of IDS] [--from --to] [--csv]`; `GET /api/energy` (JSON, `format=csv`, `format=text`); tool `running_energy` of `mcp`. `stationowl_energy::tree::tree(&plant)` (points, zones, `lines()`), `stationowl_energy::report::{report, Report}`, `stationowl_runtime::energy::report(folder, plant, &Question, now)`.
- Next step will use: `/api/energy`: `lines` (depth, id, label, after, origin), `groups` (time, period, label, `sums` in the order of the lines: taken, given, reactive, known 0..1, unsure, restarts); `shifts`, `tariffs` say what can be asked.
- Run: `cargo test -p stationowl-energy --test report`
- Decision: D-122. The plant is named, not only the folder: what hangs on what stands in the plant.
- Open: of two counters on one equipment that count the same, the first one counts; the rest of a zone holds the losses too.

### phase-12/05-page — done (f4d2432)
- What exists: `#/energy?span=day&at=2027-01-02&split=shift&of=LV/F1/Q` (`web/src/energy.ts`, bars in `bars.ts`), a link in the bar where the plant has a meter and the server keeps history; `/api/energy?span=day|week|month|year&at=DATE` with `at`, `before`, `after`, `periods`, `length` of a group; `stationowl_energy::report::Window`.
- Next step will use: `Ledger` and `report` for a simulated week.
- Run: `ONLY=energy node scripts/browser-test.js <folder>`
- Decision: the span gives the division (day: hours, week and month: days, year: months); times are those of the plant, not of the computer; a hatched place was not seen whole; a colour belongs to a shift, also where others are missing.
- Open: an hour that comes twice in autumn stands in one place of the bars; the CSV has both.

### phase-12/06-phase-end — done (7af2442)
- What exists: docs/reports/2027-01-02-phase-12-phase-end.md with what could come next; `a_week_is_what_one_calculates_by_hand` in `crates/stationowl-runtime/tests/energy.rs`; `Plant::in_language` also for shifts and tariffs.
- Next step will use: phase 13 is planned (D-123): `docs/steps/phase-13/`; `history::{trend, journal}`, `energy::read` and `calendar` are what 01 starts from.
- Run: `cargo test -p stationowl-runtime --test energy`
- Open: no real meter was read; the simulator's loads are constant, so a simulated week is flat.
