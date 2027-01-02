# Phase 13: handoff notes

### phase-13/01-figures — done (f9ded03)
- What exists: crate `stationowl-figures` (`Watch`: `tags`, `value`, `raised`, `lost`, `stop`, `start`, `cut`; `Figures` with `add`, `Measure::mean`, `State::values`, `Alarm`, `Outage`); `stationowl_runtime::figures::read(folder, plant, &moments)`, one `Figures` between each two moments.
- Next step will use: `calendar::Clock::start` for the moments; `Plant::{shifts, tariffs}` and their statements as pattern for the new words.
- Run: `cargo test -p stationowl-figures && cargo test -p stationowl-runtime --test figures`
- Decision: D-124.
- Open: half an hour of 5,000 tags, half of them changing each second, is read in 0.33 s, so such a day takes about 16 s: 03 should feed a `Watch` while it runs and read the files only after a start. A tag that the plant no longer has is left out, and a server that ends in silence loses up to ten minutes; feeding it live settles both.

### phase-13/03-written — done (2ce245f)
- What exists: `stationowl_runtime::days`: `Days::{open, look, go_on, needs}` in the `Runtime`, `read(folder, from, to) -> Kept{days, names}`, `span`, `check`; `figures-YYYY-MM.log`; `History::hold`; `history --check`, `backup` and `restore` know it.
- Next step will use: `days::read` and `Figures::add` for a month; `energy::report`; `Plant::reports`.
- Run: `cargo test -p stationowl-runtime --test days && cargo test -p stationowl-cli --test days`
- Decision: D-126: a day is read from the files after its end, so nothing is counted live.
- Open: one day of 5,000 measures takes about 150 kB, a year 55 MB; whether scans are late while such a day is closed is measured in 05.

### phase-13/02-words — done (fc87e92)
- What exists: `report DAILY "Daily report" each day [of UNITS] [values MEASURES]`; `model::report::{Report, Each}`, `Report::holds(id)`, `Plant::reports`; in the printed plant, `plan` and both languages.
- Next step will use: nothing of it; 04 draws one report for each of these lines.
- Run: `cargo test -p stationowl-core`
- Decision: D-125.

## Steps of phase 13

| Step | Status | Commit |
| --- | --- | --- |
| [01-figures](../steps/phase-13/01-figures.md) — what a day was like, out of what is recorded | done | f9ded03 |
| [02-words](../steps/phase-13/02-words.md) — which reports there are, in the plant | done | fc87e92 |
| [03-written](../steps/phase-13/03-written.md) — the server closes each day and keeps it | done | 2ce245f |
| [04-read](../steps/phase-13/04-read.md) — page, paper, command, API, tool for agents | done | d039c34 |
| [05-phase-end](../steps/phase-13/05-phase-end.md) — a month by hand, report, what comes next | done | aada6ac |

### phase-13/04-read — done (d039c34)
- What exists: `stationowl_runtime::report::{sheet, list, Sheet}` with `text` and `csv`; `stationowl report <path> --data <folder> [NAME] [--of DATE] [--csv]`; `/api/reports` (`name`, `at`, `format`, `all`); tool `running_report`; `#/reports?name=DAILY&at=2027-01-02` (`web/src/reports.ts`) with a style for A4 paper.
- Next step will use: `crates/stationowl-cli/tests/report.rs`: `live` writes two days as a server would, in under a second.
- Run: `cargo test -p stationowl-cli --test report && ONLY=reports node scripts/browser-test.js <folder>`
- Decision: a report shows what the plant and its days say now; energy is that of the same hours; without a date it is the last one that is over.

### phase-13/05-phase-end — done (aada6ac)
- What exists: a month of the factory by hand in `crates/stationowl-cli/tests/report.rs`; `scripts/load-test.py --closing` (a gigabyte of yesterday from `crates/stationowl-runtime/examples/day.rs`, closed while the server scans).
- Next step will use: the candidates in docs/reports/2027-01-02-phase-13-phase-end.md.
- Run: `python3 scripts/load-test.py --closing` (two minutes)
- Decision: D-127.
- Open: a curve over a day of a gigabyte takes 0.6 s; no midnight was waited for, the day before is closed at the start instead.
