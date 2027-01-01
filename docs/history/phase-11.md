# Phase 11 — electrical and factory devices

### phase-11/01-quantities — done (b78dbad)
- What exists: `Quantity::{ApparentPower, ReactivePower, PowerFactor, Distortion, ReactiveEnergy}` and their units in `model/quantity.rs`; `power-factor 0.9` on pump, motor, inverter, generator (P0020); `Grid::power` in stationowl-sim gives kW and kvar; P1007 names the quantity that a unit belongs to.
- Next step will use: `Kind` in `model/mod.rs`, `shapes` in stationowl-svg `symbols.rs`, `Machine::condition`, `simulated` in `review.rs`, `Order::of` in `model/command.rs`.
- Run: `cargo test -p stationowl-sim --test behaviour`
- Decision: D-112 (the phase), D-113 (`pf`). Ten of ten mistakes made on purpose are found; the first version of the tests missed two.
- Open: a motor takes no power in the simulator, because power only comes from sources: step 03.

### phase-11/02-equipment — done (183bc8f)
- What exists: `Kind::{Transformer, Disconnector, EarthingSwitch, Drive}` with `Kind::runs()`, `is_switch()`, `is_electrical()`, `one()`; `blade(kind, status)` in stationowl-svg `symbols.rs` draws a switch as it stands, dashed where nobody knows; `tests/switchroom.plant` for the tests of several crates.
- Next step will use: `Grid` in stationowl-sim `power.rs` (an earthing switch is no way on, a disconnector and a drive cut), `Machine::voltage` (behind a transformer `secondary`), `tests/switchroom.plant`.
- Run: `cargo test -p stationowl-svg`
- Decision: D-114. Thirteen of thirteen mistakes made on purpose are found; the first version of the tests missed two.
- Open: in the simulator nothing feeds the switchroom yet, so a transformer stays cold (03).
