# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** none; the user chooses, see "Waits for the user"
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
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

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-10/05-phase-end — done (this push)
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

### phase-10/03-tls-line — done (338a748)
- What exists: `crates/stationowl-mqtt/src/secure.rs`: `Trust::system()`, `Trust::file(path)`, `Distrust` with a message for each reason; `Client::connect_secure(address, (&trust, name), login, topics, timeout)`; tests with TLS in front of our broker (`tests/secure.rs`, `front`); amqtt with TLS in `scripts/mqtt-test.py`.
- Next step will use: these; the listener calls `Client::connect` in one place. `Broker` itself has no TLS: `front` can move into the crate for the simulator.
- Run: `cargo test -p stationowl-mqtt --test secure`
- Decision: D-110 (`aws-lc-rs` in place of `ring`, which rustls has marked as deprecated). For the browser stationowl-runtime is built without collector and listener, so the playground has no TLS in it.
- Open: the program does not use it yet; once it does it grows from 3.7 to 6.9 MB (measured with a makeshift call). The package needs `musl-tools`. Whether a certificate was called back is not asked.

## Tried and rejected
(none yet)
