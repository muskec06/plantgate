# Phase 13: handoff notes

### phase-13/01-figures — done (f9ded03)
- What exists: crate `stationowl-figures` (`Watch`: `tags`, `value`, `raised`, `lost`, `stop`, `start`, `cut`; `Figures` with `add`, `Measure::mean`, `State::values`, `Alarm`, `Outage`); `stationowl_runtime::figures::read(folder, plant, &moments)`, one `Figures` between each two moments.
- Next step will use: `calendar::Clock::start` for the moments; `Plant::{shifts, tariffs}` and their statements as pattern for the new words.
- Run: `cargo test -p stationowl-figures && cargo test -p stationowl-runtime --test figures`
- Decision: D-124.
- Open: half an hour of 5,000 tags, half of them changing each second, is read in 0.33 s, so such a day takes about 16 s: 03 should feed a `Watch` while it runs and read the files only after a start. A tag that the plant no longer has is left out, and a server that ends in silence loses up to ten minutes; feeding it live settles both.
