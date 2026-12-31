# stationowl progress report — 2026-12-31 — phase-9 phase end

## Summary
A plant can now take values from Modbus devices with any order of words and from MQTT brokers, and show a photo of
an equipment in its faceplate. One test runs all of it, from the text to a restored backup. Both protocols were
tried against programs by others, but still no real device was read.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 9/04-mqtt-model | d593fb6 | `source mqtt` with topics, fields and how long a value lasts |
| 9/05-mqtt-live | 9ed6d17 | Values of a broker with quality, alarms and history; passwords from the environment |
| 9/06-photo | 697037a | A photo in the faceplate, named in the plant, never by a request |
| 9/07-phase-end | this push | The whole phase in one test, measured again, what could come next |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 238 / green | 220 | green |
| 10 × 35 template plant: resolved in | 0.01 s | not kept | <1 s |
| Modbus, 5,000 tags at 1 s: CPU / memory peak / delay | 1.0 % / 26.3 MB / 72 ms | 0.9 % / 23.6 MB / 70 ms | 5,000 |
| MQTT, 5,000 tags at 1 s from 8 brokers | 2.2 % / 28.2 MB / 84 ms | — | 5,000 |
| Mistakes made on purpose that are found: 9/04, 9/05, 9/06 | 11, 19, 14 of as many | — | all |

pymodbus (24 values) and amqtt (14) agree as before. The first tests of 9/05 missed 6 of the 19 and those of 9/06 missed 2 of the 14. Agents were not measured again.

## New decisions
- D-104: names in topics, no password in the text · D-105: passwords in the environment · D-106: photos by name

## Risks and open questions
- No real device yet → `docs/guide/8-first-device.md`; the user says which one.
- main was red for some minutes on 2026-12-31: tests of speed failed on a busy CI machine → they count their own work now.

## Next: the user chooses
| Candidate | Size | What it needs |
| --- | --- | --- |
| TLS for MQTT (recommended) | 2 to 3 steps | yes to `rustls`: 15 crates, free licences, `ring` has C and assembler |
| OPC UA, reading | 6 to 8 steps | yes to `async-opcua` (MPL-2.0, 144 crates, async), or longer with our own code |
| IEC 60870-5-104 | 5 to 7 steps | the point list of a grid operator; `lib60870` is GPL and so not for us |
| MQTT with commands | 3 to 4 steps | a decision on safety: D-072 and D-103 say no so far |
