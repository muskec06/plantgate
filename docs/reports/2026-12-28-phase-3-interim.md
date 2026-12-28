# plantgate progress report — 2026-12-28 — phase 3 interim

## Summary
A plant text can now be run: `plantgate serve` reads the devices over Modbus TCP, watches the
alarms, keeps a history on disk and answers over HTTP on this computer. With `--simulate` one
command shows a living plant without any device. Alarm states survive a killed process.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 01-collector | a76c671 | Values with time and quality, one thread per device, `plantgate read` |
| 02-alarms | 0dbafad | Raise, acknowledge, return, shelve; delay and deadband; `sim --alarms` |
| 03-history | bfd2b2f | Day files with checksums, trends that keep peaks, a journal |
| 04-serve | see STATUS | HTTP on loopback: JSON, live SVG screens, a stream of changes |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 126 / green | 92 | green |
| Example tags read correctly from the simulated devices | 462 of 462 | — | all |
| External dependencies | 0 | 0 | — |

## New decisions
- D-040: shelving for 24 hours at most · D-041: a new history file for every process
- D-042: names are not checked until there is a sign-in (loopback only)

## Risks and open questions
- Never tried against a real device, only against the simulator and hand-written servers (D-007).
- Modbus RTU on a serial port is not there; a TCP gateway works with `--device`.
- Load and long runs are not measured yet → step 05.

## Next
- 05 load test, 06 phase 4 plan
- Needed from the user: nothing
