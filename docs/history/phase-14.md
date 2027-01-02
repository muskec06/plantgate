# Phase 14: step table and handoff notes

| Step | Status | Commit |
| --- | --- | --- |
| [01-words](../steps/phase-14/01-words.md) — what has to be done on a machine and how often, in the plant | done | 2dbb511 |
| [02-counted](../steps/phase-14/02-counted.md) — how much is used up; an entry when it was done; command | done | f9777b0 |
| [03-page](../steps/phase-14/03-page.md) — page, faceplate, entering, reports, tool for agents | done | f36f007 |
| [04-phase-end](../steps/phase-14/04-phase-end.md) — a year by hand, report, what comes next | done | this push |

### phase-14/01-words — done (2dbb511)
- What exists: `service GREASE "Grease the bearings" on P1 every 2000 h or 5000 starts or 6 months [soon 10 %]`; `model::service::{Service, Every, Interval, Counted}`, `Plant::services`; `set P1/GREASE every 500 h`; P1031, P1032; three services in `factory-supply`.
- Next step will use: `Every::of`: `Counted{tag, value}` is a measure of hours (`None`) or a state and the position of the value that counts; `days::read`, `span` and `Figures` for the sums.
- Run: `cargo test -p stationowl-core`
- Decision: D-129.
