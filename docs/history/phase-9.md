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
