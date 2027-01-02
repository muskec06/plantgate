# Phase 12: handoff notes

### phase-12/01-amounts — done (959a7aa)
- What exists: `crates/stationowl-energy`: `sources(&plant)` (which tags tell of energy), `Source::meter(longest)`, `Meter::read(time, Option<value * factor>)`, `Meter::take(until)` gives closed quarter hours `(start, Amount)`; `sum(slots, from, to)` gives a `Total` with `forward`, `back`, `unsure`, `known()`, `restarts`; `share(active, reactive)`.
- Next step will use: nothing of it; 03 feeds the meters from the store. To go on after a restart, read the last value once more with its old time: then it is a gap.
- Run: `cargo test -p stationowl-energy`
- Decision: D-119.
- Open: of a counter without a known power one wrong high reading counts; a counter with large steps puts a whole step into one quarter; a second counter for given energy needs a word (02).
