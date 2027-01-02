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

### phase-11/03-loads — done (d97250c)
- What exists: `crates/stationowl-sim/src/supply.rs` (`Supply`): networks with a load and a place for the grid; `Grid` in `power.rs` keeps those without a load as they were, so the examples and golden files are identical. `Machine::supplied`, `passes()`; `normally open` for breaker and disconnector.
- Next step will use: `spread` in `supply.rs` is how voltage goes on (open switch: one side; earthed: none); 04 needs the same from measured values, so not in the simulator. `tests/supply.rs` has a plant with a coupler.
- Run: `cargo test -p stationowl-sim --test supply` (sums by hand)
- Decision: D-115. Sixteen of sixteen mistakes made on purpose are found; the first version of the tests missed three.
- Measured: 1,000 motors behind ten transformers in a ring, 600 s simulated in 2.3 s.
- Open: a generator alone does not feed an island (emergency power); `review` does not compare a power range with the loads behind it.

### phase-11/04-live-lines — done (d33707a)
- What exists: `crates/stationowl-svg/src/volts.rs` (`voltages`, `Voltages::line/place`, `Voltage`), drawn in `lib.rs` (`without`, `busbar`, `crossing`) as `g.flow` groups; `voltage_text` for `render --text --at`; `web/src/legend.ts` for page and playground; `data-old` on a screen without a connection: nothing is called dead then.
- Next step will use: a device template needs the words of its positions (`moving`, `fault`, `tripped` are known) and one voltage measure, and the lines follow.
- Run: `cargo test -p stationowl-svg --test volts` (125 combinations of two feeders and a coupler); `ONLY=lines node scripts/browser-test.js`
- Decision: D-116. Electrical screens stay left to right, as all others; busbars stood upright already.
- Corrected from 11/02: in dark colours a closed disconnector or earthing switch was not to be seen (`lead` in `symbols.rs`).
- Open: two supplies that are not in phase look like one; a picture that was written to a file has no legend.

### phase-11/05-templates — done (4a2bd06)
- What exists: `templates/<name>.plant` and `.md` for energy-meter, feeder-relay, transformer-monitor, drive; `stationowl template [name] [--manual]` (`template.rs` in the cli, compiled in) and the tool `template` of `mcp`; `docs/guide/9-usual-devices.md`.
- Next step will use: `use FEEDER x N as F step station 1` with `connect BB to Q` below it, `use ENERGY_METER`, `TRANSFORMER`, `DRIVE`; `HALL` in `crates/stationowl-cli/tests/template.rs` is a small plant with all four.
- Run: `cargo test -p stationowl-cli --test template` (each value read from the simulator; manual and rows agree)
- Decision: D-117: a template is copied into the folder of the plant.
- Corrected: three currents of a feeder are three phases in the simulator, only strings of an inverter share; a protection that is `ready` says nothing about the position; `review` knows `voltage` of a breaker and `rated` of a `generic`.
- Open: no template has the status word of bits that most drives send, its manual says how to write one.

### phase-11/06-example — done (23b3191)
- What exists: `examples/factory-supply` (intake, two transformers, coupler, four shops, 15 feeders; 7 requirements, `transformer-lost.scenario`), guide page `10-electrical-plant.md`, the example in the playground (`playground.sh` joins the files of a folder), a browser test of it; the templates are in Turkish too.
- Next step will use: `docs/reports/TEMPLATE.md`; this example for its numbers.
- Run: `stationowl verify examples/factory-supply`; `ONLY=factory node scripts/browser-test.js [folder]`
- Decision: R1005 asks for a language only when the plant itself uses it, not for one that only templates bring.
- Corrected: a tripped breaker tells `open`, not `fault`, in the simulator; a busbar fed against the arrow keeps its moving lines (`flow.rs`), and nothing moves against what a meter says.
- Open: the devices of the example are plain; those with the manners of real ones stay in `scripts/device-test.py`. No eval task was written.

### phase-11/07-phase-end — done (04d2977)
- What exists: `a_factory_is_watched_over_modbus_while_it_loses_a_transformer` in `crates/stationowl-cli/tests/serve.rs`: twelve simulated devices in one process, `serve` in another; lines, values and alarms follow the loss of a transformer.
- Next step will use: the report lists six candidates; a new phase begins with its plan in docs/PROJECT.md §5 and docs/steps.
- Run: `cargo test -p stationowl-cli --test serve`
- Measured again: Modbus with 5,000 tags; MQTT was not touched and not measured.
- Open: see the notes of the steps in docs/history/phase-11.md; a generator alone feeds no island in the simulator.
