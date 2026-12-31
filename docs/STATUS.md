# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-9/07-phase-end
**Report counter:** 3 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-31-phase-9-interim.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7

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
| 9 | More devices (word order, MQTT) and photos | in progress |

## Steps of phase 9

| Step | Status | Commit |
| --- | --- | --- |
| [01-word-order](steps/phase-9/01-word-order.md) — the order of the words of a value | done | 4baecd4 |
| [02-raw-values](steps/phase-9/02-raw-values.md) — `read --raw`, 64 bits, the guide for a first device | done | 267f75e |
| [03-mqtt-line](steps/phase-9/03-mqtt-line.md) — packets, a small broker, noise | done | 4874311 |
| [04-mqtt-model](steps/phase-9/04-mqtt-model.md) — `source mqtt` in the language | done | d593fb6 |
| [05-mqtt-live](steps/phase-9/05-mqtt-live.md) — collector, quality, simulator | done | 9ed6d17 |
| [06-photo](steps/phase-9/06-photo.md) — a photo in the faceplate | done | this push |
| [07-phase-end](steps/phase-9/07-phase-end.md) — report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | which part of "Later" in docs/PROJECT.md §5, if any; commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-9/06-photo — done (this push)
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

### phase-9/04-mqtt-model — done (d593fb6)
- What exists: `Source::point` is `Point::Register(Register)` or `Point::Topic(Topic {name, field, stale, retained})`; `Source::register()`, `topic()`, `place()`, `meaning()`; `topic_row` in parser.rs, `topics` in resolve.rs (`{unit}`, `{tag}`, `{number}`); P0018, P1025, P1026; `examples/well-field` has both protocols.
- Next step will use: `source.topic()`; `Device::all` in stationowl-sim and in `collector.rs` leave topics out, so these values have quality `none` until 05; `alarms.rs` takes a broker as one station 0; `well-field` is not in the playground yet.
- Run: `stationowl tags examples/well-field`; `UPDATE_GOLDEN=1 cargo test -p stationowl-core --test golden`
- Decision: D-104; a password in the address is an error (P1026), not a finding of the review. 05 decides where it belongs and says so in its hint.
- The card went from 1422 to 1467 words. 11 of 11 mistakes made on purpose are found by the golden files.

## Tried and rejected
(none yet)
