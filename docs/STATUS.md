# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-10/04-tls-live
**Report counter:** 3 completed steps (interim report at 4; phase report at phase end)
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
| [01-a-device-with-manners](steps/phase-10/01-a-device-with-manners.md) — a simulated meter that behaves like real ones | done | f888c01 |
| [02-no-value](steps/phase-10/02-no-value.md) — a number that means "no value" | done | 49b5a41 |
| [03-tls-line](steps/phase-10/03-tls-line.md) — TLS for the MQTT client | done | this push |
| [04-tls-live](steps/phase-10/04-tls-live.md) — TLS in the plant | pending | |
| [05-phase-end](steps/phase-10/05-phase-end.md) — report, what comes next | pending | |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name (docs/RELEASE.md) |
| a first real device | which one, reading only; `docs/guide/8-first-device.md` says how; values that are known to compare with |
| a later phase | OPC UA, IEC 60870-5-104 or commands over MQTT: size and needs of each in the last report; or something else from "Later" in docs/PROJECT.md §5. Commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-10/03-tls-line — done (this push)
- What exists: `crates/stationowl-mqtt/src/secure.rs`: `Trust::system()`, `Trust::file(path)`, `Distrust` with a message for each reason; `Client::connect_secure(address, (&trust, name), login, topics, timeout)`; tests with TLS in front of our broker (`tests/secure.rs`, `front`); amqtt with TLS in `scripts/mqtt-test.py`.
- Next step will use: these; the listener calls `Client::connect` in one place. `Broker` itself has no TLS: `front` can move into the crate for the simulator.
- Run: `cargo test -p stationowl-mqtt --test secure`
- Decision: D-110 (`aws-lc-rs` in place of `ring`, which rustls has marked as deprecated). For the browser stationowl-runtime is built without collector and listener, so the playground has no TLS in it.
- Open: the program does not use it yet; once it does it grows from 3.7 to 6.9 MB (measured with a makeshift call). The package needs `musl-tools`. Whether a certificate was called back is not asked.

### phase-10/02-no-value — done (49b5a41)
- What exists: `absent 0x8000` in the rows of both protocols; `Source::absent` (raw numbers) and `Source::value(raw)`, the one place where a raw number becomes a value; `Token::Hex`; `absents` in `parser.rs`; `bits` in stationowl-modbus; `read` names values outside their range, `--raw` points at the usual numbers.
- Next step will use: nothing of it; 03 begins in stationowl-mqtt.
- Run: `python3 scripts/device-test.py` (10 manners)
- Decision: D-109.
- Open: only the manual knows such a number, so `review` and `check` cannot ask for it.

### phase-10/01-a-device-with-manners — done (f888c01)
- What exists: `tests/device` (`MANUAL.md`, `meter.py` with options for each bad manner, `meter.plant`), `scripts/device-test.py` (9 manners, in check.sh); `Client::read_patiently`, `Error::is_closed`, `Error::Station` in stationowl-modbus; `Device::ask` in `collector.rs`; `folder` in stationowl-cli.
- Next step will use: `meter.py` without `--sensor` sends 8000h for `M/TX`; `Block::values` in stationowl-runtime `plan.rs` gives None for `bad`; `source_row` in `parser.rs`.
- Run: `python3 scripts/device-test.py`
- Decision: D-107, D-108; the user agreed to `rustls` for 03. The program before this step failed 7 of the first 8 manners.
- Also corrected: `plan` and `apply` left out the requirements of a plant that was named without its folder; found by an agent (Sonnet) that connected the meter with the guide alone, at the second try.
- Open: a device that says nothing to a request that is too long stays `offline`; so do requests that take longer than 1 s.

## Tried and rejected
(none yet)
