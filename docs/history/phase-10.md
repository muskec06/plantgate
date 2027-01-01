# Phase 10 — handoff notes

### phase-10/01-a-device-with-manners — done (f888c01)
- What exists: `tests/device` (`MANUAL.md`, `meter.py` with options for each bad manner, `meter.plant`), `scripts/device-test.py` (9 manners, in check.sh); `Client::read_patiently`, `Error::is_closed`, `Error::Station` in stationowl-modbus; `Device::ask` in `collector.rs`; `folder` in stationowl-cli.
- Next step will use: `meter.py` without `--sensor` sends 8000h for `M/TX`; `Block::values` in stationowl-runtime `plan.rs` gives None for `bad`; `source_row` in `parser.rs`.
- Run: `python3 scripts/device-test.py`
- Decision: D-107, D-108; the user agreed to `rustls` for 03. The program before this step failed 7 of the first 8 manners.
- Also corrected: `plan` and `apply` left out the requirements of a plant that was named without its folder; found by an agent (Sonnet) that connected the meter with the guide alone, at the second try.
- Open: a device that says nothing to a request that is too long stays `offline`; so do requests that take longer than 1 s.

### phase-10/02-no-value — done (49b5a41)
- What exists: `absent 0x8000` in the rows of both protocols; `Source::absent` (raw numbers) and `Source::value(raw)`, the one place where a raw number becomes a value; `Token::Hex`; `absents` in `parser.rs`; `bits` in stationowl-modbus; `read` names values outside their range, `--raw` points at the usual numbers.
- Next step will use: nothing of it; 03 begins in stationowl-mqtt.
- Run: `python3 scripts/device-test.py` (10 manners)
- Decision: D-109.
- Open: only the manual knows such a number, so `review` and `check` cannot ask for it.

### phase-10/03-tls-line — done (338a748)
- What exists: `crates/stationowl-mqtt/src/secure.rs`: `Trust::system()`, `Trust::file(path)`, `Distrust` with a message for each reason; `Client::connect_secure(address, (&trust, name), login, topics, timeout)`; tests with TLS in front of our broker (`tests/secure.rs`, `front`); amqtt with TLS in `scripts/mqtt-test.py`.
- Next step will use: these; the listener calls `Client::connect` in one place. `Broker` itself has no TLS: `front` can move into the crate for the simulator.
- Run: `cargo test -p stationowl-mqtt --test secure`
- Decision: D-110 (`aws-lc-rs` in place of `ring`, which rustls has marked as deprecated). For the browser stationowl-runtime is built without collector and listener, so the playground has no TLS in it.
- Open: the program does not use it yet; once it does it grows from 3.7 to 6.9 MB (measured with a makeshift call). The package needs `musl-tools`. Whether a certificate was called back is not asked.

### phase-10/04-tls-live — done (9fb5596)
- What exists: `source mqtt tls "host:8883"` (`SourceKind::MqttTls`, P1027); `Way` in stationowl-runtime `listener.rs` (plain, near, TLS); `Addresses` is a struct now, with `authority`; `--authority` for `serve` and `read`; `load-test.py --mqtt --tls`; `serve` against amqtt in `mqtt-test.py`; the service with TLS in `package-test.sh`.
- Next step will use: nothing of it. The report is due twice: after four steps and at the end of the phase, one is enough.
- Run: `cargo test -p stationowl-runtime --test secure`
- Decision: D-111. Nine of nine mistakes made on purpose are found; the first version of the tests missed one.
- Package: the program went from 3.7 to 6.9 MB, the archive from 1.9 to 3.1 MB.
- Open: the simulator speaks no TLS, so a plant with it is rehearsed without; whether a certificate was called back is not asked; a broker that wants a certificate of the client is refused with these words.

### phase-10/05-phase-end — done (2d8fe12)
- What exists: `all_of_it` in `scripts/device-test.py`: the meter that hangs up and has no sensor, and a broker with TLS, watched by one `serve`; the broker goes, comes back with a strange certificate, then with the right one. Two mistakes put into the test on purpose make it fail.
- Next step will use: the report lists four candidates; a new phase begins with its plan in docs/PROJECT.md §5 and docs/steps.
- Run: `python3 scripts/device-test.py`
- Measured again: Modbus, MQTT and MQTT over TLS with 5,000 tags each.
- Open: the status page counts scans, which a plant with brokers only does not have; how long an open faceplate keeps the permission to command.

## Steps of phase 10

| Step | Status | Commit |
| --- | --- | --- |
| [01-a-device-with-manners](../steps/phase-10/01-a-device-with-manners.md) — a simulated meter that behaves like real ones | done | f888c01 |
| [02-no-value](../steps/phase-10/02-no-value.md) — a number that means "no value" | done | 49b5a41 |
| [03-tls-line](../steps/phase-10/03-tls-line.md) — TLS for the MQTT client | done | 338a748 |
| [04-tls-live](../steps/phase-10/04-tls-live.md) — TLS in the plant | done | 9fb5596 |
| [05-phase-end](../steps/phase-10/05-phase-end.md) — report, what comes next | done | 2d8fe12 |
