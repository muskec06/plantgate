# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-11/05-templates
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2027-01-01-phase-11-interim.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7, 9, 10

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
| 11 | Electrical and factory devices | in progress |

## Steps of phase 11

| Step | Status | Commit |
| --- | --- | --- |
| [01-quantities](steps/phase-11/01-quantities.md) — kvar, kVA, power factor, distortion | done | b78dbad |
| [02-equipment](steps/phase-11/02-equipment.md) — transformer, switchgear, drive and their symbols | done | 183bc8f |
| [03-loads](steps/phase-11/03-loads.md) — the simulator feeds loads behind a transformer | done | d97250c |
| [04-live-lines](steps/phase-11/04-live-lines.md) — what has voltage, seen at once | done | this push |
| [05-templates](steps/phase-11/05-templates.md) — meter, feeder relay, transformer monitor, drive | pending | |
| [06-example](steps/phase-11/06-example.md) — a small factory | pending | |
| [07-phase-end](steps/phase-11/07-phase-end.md) — report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-11/04-live-lines — done (this push)
- What exists: `crates/stationowl-svg/src/volts.rs` (`voltages`, `Voltages::line/place`, `Voltage`), drawn in `lib.rs` (`without`, `busbar`, `crossing`) as `g.flow` groups; `voltage_text` for `render --text --at`; `web/src/legend.ts` for page and playground; `data-old` on a screen without a connection: nothing is called dead then.
- Next step will use: a device template needs the words of its positions (`moving`, `fault`, `tripped` are known) and one voltage measure, and the lines follow.
- Run: `cargo test -p stationowl-svg --test volts` (125 combinations of two feeders and a coupler); `ONLY=lines node scripts/browser-test.js`
- Decision: D-116. Electrical screens stay left to right, as all others; busbars stood upright already.
- Corrected from 11/02: in dark colours a closed disconnector or earthing switch was not to be seen (`lead` in `symbols.rs`).
- Open: two supplies that are not in phase look like one; a picture that was written to a file has no legend.

### phase-11/03-loads — done (d97250c)
- What exists: `crates/stationowl-sim/src/supply.rs` (`Supply`): networks with a load and a place for the grid; `Grid` in `power.rs` keeps those without a load as they were, so the examples and golden files are identical. `Machine::supplied`, `passes()`; `normally open` for breaker and disconnector.
- Next step will use: `spread` in `supply.rs` is how voltage goes on (open switch: one side; earthed: none); 04 needs the same from measured values, so not in the simulator. `tests/supply.rs` has a plant with a coupler.
- Run: `cargo test -p stationowl-sim --test supply` (sums by hand)
- Decision: D-115. Sixteen of sixteen mistakes made on purpose are found; the first version of the tests missed three.
- Measured: 1,000 motors behind ten transformers in a ring, 600 s simulated in 2.3 s.
- Open: a generator alone does not feed an island (emergency power); `review` does not compare a power range with the loads behind it.

### phase-11/02-equipment — done (183bc8f)
- What exists: `Kind::{Transformer, Disconnector, EarthingSwitch, Drive}` with `Kind::runs()`, `is_switch()`, `is_electrical()`, `one()`; `blade(kind, status)` in stationowl-svg `symbols.rs` draws a switch as it stands, dashed where nobody knows; `tests/switchroom.plant` for the tests of several crates.
- Next step will use: `Grid` in stationowl-sim `power.rs` (an earthing switch is no way on, a disconnector and a drive cut), `Machine::voltage` (behind a transformer `secondary`), `tests/switchroom.plant`.
- Run: `cargo test -p stationowl-svg`
- Decision: D-114. Thirteen of thirteen mistakes made on purpose are found; the first version of the tests missed two.
- Open: in the simulator nothing feeds the switchroom yet, so a transformer stays cold (03).

## Tried and rejected
(none yet)
