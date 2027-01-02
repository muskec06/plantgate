# Phase 13: handoff notes

### phase-13/01-figures — done (f9ded03)
- What exists: crate `stationowl-figures` (`Watch`: `tags`, `value`, `raised`, `lost`, `stop`, `start`, `cut`; `Figures` with `add`, `Measure::mean`, `State::values`, `Alarm`, `Outage`); `stationowl_runtime::figures::read(folder, plant, &moments)`, one `Figures` between each two moments.
- Next step will use: `calendar::Clock::start` for the moments; `Plant::{shifts, tariffs}` and their statements as pattern for the new words.
- Run: `cargo test -p stationowl-figures && cargo test -p stationowl-runtime --test figures`
- Decision: D-124.
- Open: half an hour of 5,000 tags, half of them changing each second, is read in 0.33 s, so such a day takes about 16 s: 03 should feed a `Watch` while it runs and read the files only after a start. A tag that the plant no longer has is left out, and a server that ends in silence loses up to ten minutes; feeding it live settles both.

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
| [05-phase-end](../steps/phase-13/05-phase-end.md) — a month by hand, report, what comes next | done | the commit of the report |
