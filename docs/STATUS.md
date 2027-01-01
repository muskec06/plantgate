# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-11/02-equipment
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2027-01-01-phase-10-phase-end.md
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
| [01-quantities](steps/phase-11/01-quantities.md) — kvar, kVA, power factor, distortion | done | this push |
| [02-equipment](steps/phase-11/02-equipment.md) — transformer, switchgear, drive and their symbols | pending | |
| [03-loads](steps/phase-11/03-loads.md) — the simulator feeds loads behind a transformer | pending | |
| [04-live-lines](steps/phase-11/04-live-lines.md) — what has voltage, seen at once | pending | |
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

### phase-11/01-quantities — done (this push)
- What exists: `Quantity::{ApparentPower, ReactivePower, PowerFactor, Distortion, ReactiveEnergy}` and their units in `model/quantity.rs`; `power-factor 0.9` on pump, motor, inverter, generator (P0020); `Grid::power` in stationowl-sim gives kW and kvar; P1007 names the quantity that a unit belongs to.
- Next step will use: `Kind` in `model/mod.rs`, `shapes` in stationowl-svg `symbols.rs`, `Machine::condition`, `simulated` in `review.rs`, `Order::of` in `model/command.rs`.
- Run: `cargo test -p stationowl-sim --test behaviour`
- Decision: D-112 (the phase), D-113 (`pf`). Ten of ten mistakes made on purpose are found; the first version of the tests missed two.
- Open: a motor takes no power in the simulator, because power only comes from sources: step 03.

### phase-10/05-phase-end — done (2d8fe12)
- What exists: `all_of_it` in `scripts/device-test.py`: the meter that hangs up and has no sensor, and a broker with TLS, watched by one `serve`; the broker goes, comes back with a strange certificate, then with the right one. Two mistakes put into the test on purpose make it fail.
- Next step will use: the report lists four candidates; a new phase begins with its plan in docs/PROJECT.md §5 and docs/steps.
- Run: `python3 scripts/device-test.py`
- Measured again: Modbus, MQTT and MQTT over TLS with 5,000 tags each.
- Open: the status page counts scans, which a plant with brokers only does not have; how long an open faceplate keeps the permission to command.

### phase-10/04-tls-live — done (9fb5596)
- What exists: `source mqtt tls "host:8883"` (`SourceKind::MqttTls`, P1027); `Way` in stationowl-runtime `listener.rs` (plain, near, TLS); `Addresses` is a struct now, with `authority`; `--authority` for `serve` and `read`; `load-test.py --mqtt --tls`; `serve` against amqtt in `mqtt-test.py`; the service with TLS in `package-test.sh`.
- Next step will use: nothing of it. The report is due twice: after four steps and at the end of the phase, one is enough.
- Run: `cargo test -p stationowl-runtime --test secure`
- Decision: D-111. Nine of nine mistakes made on purpose are found; the first version of the tests missed one.
- Package: the program went from 3.7 to 6.9 MB, the archive from 1.9 to 3.1 MB.
- Open: the simulator speaks no TLS, so a plant with it is rehearsed without; whether a certificate was called back is not asked; a broker that wants a certificate of the client is refused with these words.

## Tried and rejected
(none yet)
