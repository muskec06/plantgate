# Phase 9 — handoff notes

### phase-9/01-word-order — done (4baecd4)
- What exists: `WordOrder` and `Source::encoding` in stationowl-core `model/mod.rs`, `order abcd|cdab|badc|dcba` after TYPE in `parser.rs` (`source_row`), `ordered` in stationowl-modbus `value.rs`.
- Next step will use: `decode(words, value_type, order, scale, offset)`; `ordered` turns registers for any number of words, so types of 64 bits fit.
- Run: `python3 scripts/modbus-test.py` (22 values, all four orders against pymodbus)
- The energy meter of `examples/solar-small` answers in `cdab`; golden files of unchanged plants are identical.
- Open: nothing warns about a wrong order; that is what `read --raw` is for.

### phase-9/02-raw-values — done (267f75e)
- What exists: `read --raw <tag>` in stationowl-cli `read.rs` (`raw`, `meanings`), `ask(source, others)` in stationowl-runtime `collector.rs`, `u64 i64 f64`, `docs/guide/8-first-device.md`, `crates/stationowl-cli/tests/read.rs`.
- Next step will use: nothing of it; the tour of the noise test is in docs/history/phase-8.md (07-line-noise).
- Run: `stationowl read <path> --raw <tag> [--device a=b]`
- The last line names the types and orders that fall into the range of the measure; without a range it says nothing, and with every register 0 it says so.
- Open: a wrong length is not found by itself, because nothing beside the tag is asked for.

### phase-9/03-mqtt-line — done (4874311)
- What exists: `stationowl-mqtt`: `packet.rs` (`Packet`, `Splitter`), `client.rs` (`Client::connect(address, &Login, &topics, timeout)`, `next(wait)`, `refused()`), `broker.rs` (`Broker::start(port, key)`, `publish(topic, payload, keep)`; 127.0.0.1 only).
- Next step will use: nothing of it; topics are at most `MAX_TOPIC` = 1024 bytes and have no `+` or `#`. 05 uses all: `next` pings, so it must be called again and again, and `Message::retained` is D-101.
- Run: `cargo test -p stationowl-mqtt`; `scripts/mqtt-test.py` against amqtt, both ways.
- Decision: D-103, watched by `no_other_program_can_write` in stationowl-command; a payload over 64 KiB is left out and the connection stays.
- 14 of 14 mistakes made on purpose are found; the first version of the tests missed 3.

### phase-9/04-mqtt-model — done (d593fb6)
- What exists: `Source::point` is `Point::Register(Register)` or `Point::Topic(Topic {name, field, stale, retained})`; `Source::register()`, `topic()`, `place()`, `meaning()`; `topic_row` in parser.rs, `topics` in resolve.rs (`{unit}`, `{tag}`, `{number}`); P0018, P1025, P1026; `examples/well-field` has both protocols.
- Next step will use: `source.topic()`; `Device::all` in stationowl-sim and in `collector.rs` leave topics out, so these values have quality `none` until 05; `alarms.rs` takes a broker as one station 0; `well-field` is not in the playground yet.
- Run: `stationowl tags examples/well-field`; `UPDATE_GOLDEN=1 cargo test -p stationowl-core --test golden`
- Decision: D-104; a password in the address is an error (P1026), not a finding of the review. 05 decides where it belongs and says so in its hint.
- The card went from 1422 to 1467 words. 11 of 11 mistakes made on purpose are found by the golden files.

### phase-9/05-mqtt-live — done (9ed6d17)
- What exists: stationowl-runtime `listener.rs` (`Listener::turn`, `expect`, `Want::value`, `variables`, `unprotected`), `collector.rs` (`Line::Asked|Heard`), `scan_once(plant, others, wait)`; stationowl-sim `teller.rs` (`Teller::all`, `Told::payload`); `Served` in stationowl-cli has devices and voices; `Json` lives in stationowl-core now.
- Next step will use: nothing of it; photos are in the faceplate only (D-102).
- Run: `stationowl serve examples/well-field --simulate`; `cargo test -p stationowl-runtime --test listen`; `scripts/load-test.py --mqtt`
- Decision: D-105. `stationowl-command` waits 3 s for a broker; a value that is not told by then holds the command back.
- Load: 5000 of 5000 tags from 8 brokers, a message each a second: 2.2 % of a core. 19 of 19 mistakes made on purpose are found; the first version of the tests missed 6.
- Open: the status page counts scans, which a plant with brokers only does not have.

## Steps of phase 9

| Step | Status | Commit |
| --- | --- | --- |
| [01-word-order](../steps/phase-9/01-word-order.md) — the order of the words of a value | done | 4baecd4 |
| [02-raw-values](../steps/phase-9/02-raw-values.md) — `read --raw`, 64 bits, the guide for a first device | done | 267f75e |
| [03-mqtt-line](../steps/phase-9/03-mqtt-line.md) — packets, a small broker, noise | done | 4874311 |
| [04-mqtt-model](../steps/phase-9/04-mqtt-model.md) — `source mqtt` in the language | done | d593fb6 |
| [05-mqtt-live](../steps/phase-9/05-mqtt-live.md) — collector, quality, simulator | done | 9ed6d17 |
| [06-photo](../steps/phase-9/06-photo.md) — a photo in the faceplate | done | 697037a |
| [07-phase-end](../steps/phase-9/07-phase-end.md) — report, what comes next | done | 7b36edb |

### phase-9/06-photo — done (697037a)
- What exists: `Equipment::photo()` and `is_photo` in stationowl-core (P0019, R1014, `review` takes the faults of photos); `stationowl_web::photo::read(folder, name)`, `GET /api/photo?of=ID`, `Model::folder`; `web/src/photo.ts`; `stationowl_backup::pack(data, plant, photos, target)`.
- Next step will use: nothing of it; 07 writes the report and asks what comes next.
- Run: `cargo test -p stationowl-web --test photo`; `node scripts/browser-test.js <folder>` makes its own photo.
- Decision: D-106. 14 of 14 mistakes made on purpose are found; the first version of the tests missed 2. A large photo leaves the bar with the alarms in sight; the review names the line of the equipment, also when a `set` gave it the photo.
- Open: a service or server that was started without the path of the plant shows no photos; the page then has none, and says nothing.

### phase-9/07-phase-end — done (7b36edb)
- What exists: `crates/stationowl-cli/tests/whole.rs`, the phase in one run: devices as a process of their own, read, serve, photo, backup, both lines lost, restore, serve again; the report with the candidates for phase 10.
- Next step will use: the user's choice; then write `docs/steps/phase-10/` and the table here.
- Run: `cargo test -p stationowl-cli --test whole`
- Measured again: Modbus load (1.0 % of a core, 26.3 MB), pymodbus, amqtt, the package.
- Open: the status page counts scans, which a plant with brokers only does not have; how long an open faceplate keeps the permission to command.
