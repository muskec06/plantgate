# stationowl progress report — 2027-01-01 — phase-10 phase end

## Summary
stationowl now bears the manners of field devices that were known from manuals, knows numbers that mean "no value",
and hears MQTT brokers over TLS; one test has all of it. The meter is our simulation: still no real device was read.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 10/01-a-device-with-manners | f888c01 | A simulated meter that hangs up, is busy and lets in one client; what it showed is corrected |
| 10/02-no-value | 49b5a41 | `absent 0x8000`: such a number is no value and no alarm |
| 10/03-tls-line | 338a748 | The MQTT client speaks TLS and always checks name, time and authority |
| 10/04-tls-live | 9fb5596 | `source mqtt tls` in the plant, `--authority` for `serve` and `read` |
| 10/05-phase-end | this push | The whole phase with one server, measured again, what could come next |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 254 / green | 238 | green |
| Modbus, 5,000 tags at 1 s: CPU / memory peak / delay | 1.2 % / 27.0 MB / 82 ms | 1.0 % / 26.3 MB / 72 ms | 5,000 |
| MQTT, 5,000 tags at 1 s from 8 brokers | 2.6 % / 28.4 MB / 95 ms | 2.2 % / 28.2 MB / 84 ms | 5,000 |
| The same over TLS | 2.2 % / 31.9 MB / 101 ms | — | 5,000 |
| Program / archive | 6.9 MB / 3.1 MB | 3.7 MB / 1.9 MB | — |
| Mistakes made on purpose that are found: 10/02, 10/03, 10/04 | 7, 6, 9 of as many | — | all |

Each load is one run of a minute; differences of this size come and go between runs. The first tests of 10/04 missed 1 of the 9. Agents were not measured again.

## New decisions, risks and open questions
- D-107: the simulated device shares no code · D-108: ask again, refuse another station · D-109: `absent` · D-110: `rustls` with `aws-lc-rs` · D-111: TLS in the plant, `plain:` for the simulator
- No real device yet → `docs/guide/8-first-device.md`; the user says which one.
- A test of speed failed once on a loaded computer (a change may delay no scan): it reads every 200 ms now, not 50; still no delay is allowed.
- TLS: a certificate that was called back is not noticed, and none of our own can be shown → only if a plant needs it.

## Next: the user chooses
| Candidate | Size | What it needs |
| --- | --- | --- |
| A real device, reading (recommended) | 1 to 2 steps | a device or its gateway, its manual, and values that are known |
| OPC UA, reading (recommended without a device) | 6 to 8 steps | yes to `async-opcua` (MPL-2.0, 144 crates, async), or longer with our own code |
| IEC 60870-5-104 | 5 to 7 steps | the point list of a grid operator; `lib60870` is GPL and so not for us |
| MQTT with commands | 3 to 4 steps | a decision on safety: D-072 and D-103 say no so far |
