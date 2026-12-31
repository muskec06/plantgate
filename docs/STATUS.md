# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** none; the user chooses phase 10 (below)
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-31-phase-9-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7, 9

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

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| phase 10 | TLS for MQTT, OPC UA, IEC 60870-5-104 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-9/07-phase-end — done (this push)
- What exists: `crates/stationowl-cli/tests/whole.rs`, the phase in one run: devices as a process of their own, read, serve, photo, backup, both lines lost, restore, serve again; the report with the candidates for phase 10.
- Next step will use: the user's choice; then write `docs/steps/phase-10/` and the table here.
- Run: `cargo test -p stationowl-cli --test whole`
- Measured again: Modbus load (1.0 % of a core, 26.3 MB), pymodbus, amqtt, the package.
- Open: the status page counts scans, which a plant with brokers only does not have; how long an open faceplate keeps the permission to command.

### phase-9/06-photo — done (697037a)
- What exists: `Equipment::photo()` and `is_photo` in stationowl-core (P0019, R1014, `review` takes the faults of photos); `stationowl_web::photo::read(folder, name)`, `GET /api/photo?of=ID`, `Model::folder`; `web/src/photo.ts`; `stationowl_backup::pack(data, plant, photos, target)`.
- Next step will use: nothing of it; 07 writes the report and asks what comes next.
- Run: `cargo test -p stationowl-web --test photo`; `node scripts/browser-test.js <folder>` makes its own photo.
- Decision: D-106. 14 of 14 mistakes made on purpose are found; the first version of the tests missed 2. A large photo leaves the bar with the alarms in sight; the review names the line of the equipment, also when a `set` gave it the photo.
- Open: a service or server that was started without the path of the plant shows no photos; the page then has none, and says nothing.

### phase-9/05-mqtt-live — done (9ed6d17)
- What exists: stationowl-runtime `listener.rs` (`Listener::turn`, `expect`, `Want::value`, `variables`, `unprotected`), `collector.rs` (`Line::Asked|Heard`), `scan_once(plant, others, wait)`; stationowl-sim `teller.rs` (`Teller::all`, `Told::payload`); `Served` in stationowl-cli has devices and voices; `Json` lives in stationowl-core now.
- Next step will use: nothing of it; photos are in the faceplate only (D-102).
- Run: `stationowl serve examples/well-field --simulate`; `cargo test -p stationowl-runtime --test listen`; `scripts/load-test.py --mqtt`
- Decision: D-105. `stationowl-command` waits 3 s for a broker; a value that is not told by then holds the command back.
- Load: 5000 of 5000 tags from 8 brokers, a message each a second: 2.2 % of a core. 19 of 19 mistakes made on purpose are found; the first version of the tests missed 6.
- Open: the status page counts scans, which a plant with brokers only does not have.

## Tried and rejected
(none yet)
