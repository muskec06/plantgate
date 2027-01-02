# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-12/02-calendar
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2027-01-02-phase-11-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11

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
| 11 | Electrical and factory devices | done |
| 12 | Energy: how much, where and when | in progress |

## Steps of phase 12

| Step | Status | Commit |
| --- | --- | --- |
| [01-amounts](steps/phase-12/01-amounts.md) — kWh from counters or power, with gaps told | done | this push |
| [02-calendar](steps/phase-12/02-calendar.md) — local time, shifts and tariffs in the plant | pending | |
| [03-kept](steps/phase-12/03-kept.md) — quarter hours on disk, longer than `--keep` | pending | |
| [04-report](steps/phase-12/04-report.md) — `stationowl energy`, API, tool for agents | pending | |
| [05-page](steps/phase-12/05-page.md) — bars, table and CSV in the browser | pending | |
| [06-phase-end](steps/phase-12/06-phase-end.md) — report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104, IEC 61850 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-12/01-amounts — done (this push)
- What exists: `crates/stationowl-energy`: `sources(&plant)` (which tags tell of energy), `Source::meter(longest)`, `Meter::read(time, Option<value * factor>)`, `Meter::take(until)` gives closed quarter hours `(start, Amount)`; `sum(slots, from, to)` gives a `Total` with `forward`, `back`, `unsure`, `known()`, `restarts`; `share(active, reactive)`.
- Next step will use: nothing of it; 03 feeds the meters from the store. To go on after a restart, read the last value once more with its old time: then it is a gap.
- Run: `cargo test -p stationowl-energy`
- Decision: D-119.
- Open: of a counter without a known power one wrong high reading counts; a counter with large steps puts a whole step into one quarter; a second counter for given energy needs a word (02).

### phase-11/07-phase-end — done (04d2977)
- What exists: `a_factory_is_watched_over_modbus_while_it_loses_a_transformer` in `crates/stationowl-cli/tests/serve.rs`: twelve simulated devices in one process, `serve` in another; lines, values and alarms follow the loss of a transformer.
- Next step will use: the report lists six candidates; a new phase begins with its plan in docs/PROJECT.md §5 and docs/steps.
- Run: `cargo test -p stationowl-cli --test serve`
- Measured again: Modbus with 5,000 tags; MQTT was not touched and not measured.
- Open: see the notes of the steps in docs/history/phase-11.md; a generator alone feeds no island in the simulator.

### phase-11/06-example — done (23b3191)
- What exists: `examples/factory-supply` (intake, two transformers, coupler, four shops, 15 feeders; 7 requirements, `transformer-lost.scenario`), guide page `10-electrical-plant.md`, the example in the playground (`playground.sh` joins the files of a folder), a browser test of it; the templates are in Turkish too.
- Next step will use: `docs/reports/TEMPLATE.md`; this example for its numbers.
- Run: `stationowl verify examples/factory-supply`; `ONLY=factory node scripts/browser-test.js [folder]`
- Decision: R1005 asks for a language only when the plant itself uses it, not for one that only templates bring.
- Corrected: a tripped breaker tells `open`, not `fault`, in the simulator; a busbar fed against the arrow keeps its moving lines (`flow.rs`), and nothing moves against what a meter says.
- Open: the devices of the example are plain; those with the manners of real ones stay in `scripts/device-test.py`. No eval task was written.

## Tried and rejected
(none yet)
