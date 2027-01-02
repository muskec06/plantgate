# stationowl progress report — 2027-01-02 — phase-11 phase end

## Summary
The electrical supply of a factory can be written, simulated and watched: transformers, switchgear, feeders, drives, and
which lines carry power. One test runs such a factory over Modbus while it loses a transformer. All devices are simulated
and only read; no real one was tried.

## Completed steps (since the interim report)
| Step | Commit | One sentence |
| --- | --- | --- |
| 11/05-templates | 4a2bd06 | Meter, feeder relay, transformer monitor and drive, copied with one command, with manuals |
| 11/06-example | 23b3191 | A factory with two transformers, a coupler and 15 feeders; its requirements; a guide page |
| 11/07-phase-end | this push | The whole phase with one server, measured again, what could come next |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / browser tests | 295 / 23, green | 284 / 21 | green |
| Modbus, 5,000 tags at 1 s: CPU / memory peak / delay | 1.0 % / 27.9 MB / 72 ms | 1.2 % / 27.0 MB / 82 ms | 5,000 |
| Program / archive | 7.0 MB / 3.2 MB | 6.9 MB / 3.1 MB | — |
| Factory: source lines / tags / alarms | 162 / 159 / 57 | — | — |
| Factory: an hour simulated | 0.16 s | — | — |

One run each; MQTT and agents not again. Of mistakes made on purpose the first tests missed 1 of 9 in 11/05 (an example range, left so) and 2 of 5 in 11/06 (found now).

## New decisions, risks and open questions
- D-117: templates are copied beside the plant, not referred to.
- Looking at the example showed three mistakes that no test had: a tripped breaker told "fault", feeders behind a coupler
  stood still, English plants were asked for Turkish. Corrected and tested.
- The register maps and manners of the templates are our own → the first real device decides, reading only.

## Next: the user chooses
| Candidate | Size | What it needs |
| --- | --- | --- |
| A real device, reading (recommended) | 1 to 2 steps | a device or its gateway, its manual, and values that are known |
| Energy per feeder, day and shift (recommended without a device) | 4 to 5 steps | nothing from outside; shifts and tariffs are written in the plant |
| OPC UA, reading | 6 to 8 steps | yes to `async-opcua` (MPL-2.0, 144 crates, async), or longer with our own code |
| IEC 60870-5-104 | 5 to 7 steps | the point list of a grid operator; `lib60870` is GPL and so not for us |
| IEC 61850, reading | 8 steps or more, a guess | the description file (SCL) of a real relay; `libiec61850` is GPL and so not for us |
| MQTT with commands | 3 to 4 steps | a decision on safety: D-072 and D-103 say no so far |
