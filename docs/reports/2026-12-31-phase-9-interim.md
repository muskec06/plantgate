# stationowl progress report — 2026-12-31 — phase-9 interim

## Summary
Modbus is ready for a first real device: every order of words, 64 bits, and a command that shows what a device
really sends. MQTT has its packets, a client that only listens and a broker for the simulator; plants cannot use
it yet (9/04, 9/05). Both protocols are tried against programs by others in CI. No real device was read so far.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 8/09-one-clock | 2b4f7c5 | The clock is read only where something is waited for, and clippy refuses it elsewhere |
| 9/01-word-order | 4baecd4 | `order abcd, cdab, badc, dcba` for values in several registers |
| 9/02-raw-values | 267f75e | `read --raw`, `u64 i64 f64`, a guide page for the first real device |
| 9/03-mqtt-line | this push | `stationowl-mqtt` without dependencies |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 220 / green | 208 | green |
| Values read from pymodbus | 24 | 18 | all right |
| Values between us and amqtt, both ways | 14 | — | all right |
| MQTT noise: cases in check.sh; once by hand | 90,600; 1,359,000 | — | no panic |
| Mistakes made on purpose in MQTT that are found | 14 of 14 | — | all |

Load, `check` time and agents were not measured again. The first version of the MQTT tests missed 3 of the 14.

## New decisions
- D-098: the clock · D-099: what phase 9 is · D-100: MQTT is our own code · D-101: `stale` and `retained`
- D-102: photos only in the faceplate · D-103: nothing here can publish to a broker of a plant

## Risks and open questions
- No TLS: a password for a broker goes over the network as it is → a tunnel, or a broker on site (9/05 says so).
- Two flaky jobs in CI since the last report: one test was wrong (corrected), one download hung (a new try).

## Next
- 9/04-mqtt-model, 9/05-mqtt-live, 9/06-photo, 9/07-phase-end
- Needed from the user: a first real device (reading only), whenever there is one
