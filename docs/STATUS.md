# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-9/05-mqtt-live
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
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
| [04-mqtt-model](steps/phase-9/04-mqtt-model.md) — `source mqtt` in the language | done | this push |
| [05-mqtt-live](steps/phase-9/05-mqtt-live.md) — collector, quality, simulator | pending | |
| [06-photo](steps/phase-9/06-photo.md) — a photo in the faceplate | pending | |
| [07-phase-end](steps/phase-9/07-phase-end.md) — report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | which part of "Later" in docs/PROJECT.md §5, if any; commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-9/04-mqtt-model — done (this push)
- What exists: `Source::point` is `Point::Register(Register)` or `Point::Topic(Topic {name, field, stale, retained})`; `Source::register()`, `topic()`, `place()`, `meaning()`; `topic_row` in parser.rs, `topics` in resolve.rs (`{unit}`, `{tag}`, `{number}`); P0018, P1025, P1026; `examples/well-field` has both protocols.
- Next step will use: `source.topic()`; `Device::all` in stationowl-sim and in `collector.rs` leave topics out, so these values have quality `none` until 05; `alarms.rs` takes a broker as one station 0; `well-field` is not in the playground yet.
- Run: `stationowl tags examples/well-field`; `UPDATE_GOLDEN=1 cargo test -p stationowl-core --test golden`
- Decision: D-104; a password in the address is an error (P1026), not a finding of the review. 05 decides where it belongs and says so in its hint.
- The card went from 1422 to 1467 words. 11 of 11 mistakes made on purpose are found by the golden files.

### phase-9/03-mqtt-line — done (4874311)
- What exists: `stationowl-mqtt`: `packet.rs` (`Packet`, `Splitter`), `client.rs` (`Client::connect(address, &Login, &topics, timeout)`, `next(wait)`, `refused()`), `broker.rs` (`Broker::start(port, key)`, `publish(topic, payload, keep)`; 127.0.0.1 only).
- Next step will use: nothing of it; topics are at most `MAX_TOPIC` = 1024 bytes and have no `+` or `#`. 05 uses all: `next` pings, so it must be called again and again, and `Message::retained` is D-101.
- Run: `cargo test -p stationowl-mqtt`; `scripts/mqtt-test.py` against amqtt, both ways.
- Decision: D-103, watched by `no_other_program_can_write` in stationowl-command; a payload over 64 KiB is left out and the connection stays.
- 14 of 14 mistakes made on purpose are found; the first version of the tests missed 3.

### phase-9/02-raw-values — done (267f75e)
- What exists: `read --raw <tag>` in stationowl-cli `read.rs` (`raw`, `meanings`), `ask(source, others)` in stationowl-runtime `collector.rs`, `u64 i64 f64`, `docs/guide/8-first-device.md`, `crates/stationowl-cli/tests/read.rs`.
- Next step will use: nothing of it; the tour of the noise test is in docs/history/phase-8.md (07-line-noise).
- Run: `stationowl read <path> --raw <tag> [--device a=b]`
- The last line names the types and orders that fall into the range of the measure; without a range it says nothing, and with every register 0 it says so.
- Open: a wrong length is not found by itself, because nothing beside the tag is asked for.

## Tried and rejected
(none yet)
