# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-11/07-phase-end
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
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
| [04-live-lines](steps/phase-11/04-live-lines.md) — what has voltage, seen at once | done | d33707a |
| [05-templates](steps/phase-11/05-templates.md) — meter, feeder relay, transformer monitor, drive | done | 4a2bd06 |
| [06-example](steps/phase-11/06-example.md) — a small factory | done | this push |
| [07-phase-end](steps/phase-11/07-phase-end.md) — report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-11/06-example — done (this push)
- What exists: `examples/factory-supply` (intake, two transformers, coupler, four shops, 15 feeders; 7 requirements, `transformer-lost.scenario`), guide page `10-electrical-plant.md`, the example in the playground (`playground.sh` joins the files of a folder), a browser test of it; the templates are in Turkish too.
- Next step will use: `docs/reports/TEMPLATE.md`; this example for its numbers.
- Run: `stationowl verify examples/factory-supply`; `ONLY=factory node scripts/browser-test.js [folder]`
- Decision: R1005 asks for a language only when the plant itself uses it, not for one that only templates bring.
- Corrected: a tripped breaker tells `open`, not `fault`, in the simulator; a busbar fed against the arrow keeps its moving lines (`flow.rs`), and nothing moves against what a meter says.
- Open: the devices of the example are plain; those with the manners of real ones stay in `scripts/device-test.py`. No eval task was written.

### phase-11/05-templates — done (4a2bd06)
- What exists: `templates/<name>.plant` and `.md` for energy-meter, feeder-relay, transformer-monitor, drive; `stationowl template [name] [--manual]` (`template.rs` in the cli, compiled in) and the tool `template` of `mcp`; `docs/guide/9-usual-devices.md`.
- Next step will use: `use FEEDER x N as F step station 1` with `connect BB to Q` below it, `use ENERGY_METER`, `TRANSFORMER`, `DRIVE`; `HALL` in `crates/stationowl-cli/tests/template.rs` is a small plant with all four.
- Run: `cargo test -p stationowl-cli --test template` (each value read from the simulator; manual and rows agree)
- Decision: D-117: a template is copied into the folder of the plant.
- Corrected: three currents of a feeder are three phases in the simulator, only strings of an inverter share; a protection that is `ready` says nothing about the position; `review` knows `voltage` of a breaker and `rated` of a `generic`.
- Open: no template has the status word of bits that most drives send, its manual says how to write one.

### phase-11/04-live-lines — done (d33707a)
- What exists: `crates/stationowl-svg/src/volts.rs` (`voltages`, `Voltages::line/place`, `Voltage`), drawn in `lib.rs` (`without`, `busbar`, `crossing`) as `g.flow` groups; `voltage_text` for `render --text --at`; `web/src/legend.ts` for page and playground; `data-old` on a screen without a connection: nothing is called dead then.
- Next step will use: a device template needs the words of its positions (`moving`, `fault`, `tripped` are known) and one voltage measure, and the lines follow.
- Run: `cargo test -p stationowl-svg --test volts` (125 combinations of two feeders and a coupler); `ONLY=lines node scripts/browser-test.js`
- Decision: D-116. Electrical screens stay left to right, as all others; busbars stood upright already.
- Corrected from 11/02: in dark colours a closed disconnector or earthing switch was not to be seen (`lead` in `symbols.rs`).
- Open: two supplies that are not in phase look like one; a picture that was written to a file has no legend.

## Tried and rejected
(none yet)
