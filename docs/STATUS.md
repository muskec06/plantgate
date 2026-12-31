# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-10/02-no-value
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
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
| 10 | Manners of real devices, TLS for MQTT | in progress |

## Steps of phase 10

| Step | Status | Commit |
| --- | --- | --- |
| [01-a-device-with-manners](steps/phase-10/01-a-device-with-manners.md) — a simulated meter that behaves like real ones | done | this push |
| [02-no-value](steps/phase-10/02-no-value.md) — a number that means "no value" | pending | |
| [03-tls-line](steps/phase-10/03-tls-line.md) — TLS for the MQTT client | pending | |
| [04-tls-live](steps/phase-10/04-tls-live.md) — TLS in the plant | pending | |
| [05-phase-end](steps/phase-10/05-phase-end.md) — report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-10/01-a-device-with-manners — done (this push)
- What exists: `tests/device` (`MANUAL.md`, `meter.py` with options for each bad manner, `meter.plant`), `scripts/device-test.py` (9 manners, in check.sh); `Client::read_patiently`, `Error::is_closed`, `Error::Station` in stationowl-modbus; `Device::ask` in `collector.rs`; `folder` in stationowl-cli.
- Next step will use: `meter.py` without `--sensor` sends 8000h for `M/TX`; `Block::values` in stationowl-runtime `plan.rs` gives None for `bad`; `source_row` in `parser.rs`.
- Run: `python3 scripts/device-test.py`
- Decision: D-107, D-108; the user agreed to `rustls` for 03. The program before this step failed 7 of the first 8 manners.
- Also corrected: `plan` and `apply` left out the requirements of a plant that was named without its folder; found by an agent (Sonnet) that connected the meter with the guide alone, at the second try.
- Open: a device that says nothing to a request that is too long stays `offline`; so do requests that take longer than 1 s.

### phase-9/07-phase-end — done (7b36edb)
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

## Tried and rejected
(none yet)
