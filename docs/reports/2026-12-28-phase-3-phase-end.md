# plantgate progress report — 2026-12-28 — phase 3 phase end

## Summary
Phase 3 is finished: one process collects, watches alarms, keeps history and answers over HTTP on
this computer. The acceptance line of PROJECT.md holds in this container: 5,000 tags at one
second, all scans in time.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 05-load-test | a49eb67 | Measured for a minute; history packed to less than half; screens laid out once |
| 06-phase-4-plan | see STATUS | Seven step files for the web UI |

(Steps 01–04: docs/reports/2026-12-28-phase-3-interim.md.)

## Metrics (load: results/load-test.json, simulated devices on the same computer)
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 127 / green | 126 | green |
| Scans in time, 5,000 tags on 8 devices | 480 of 480 | — | all |
| Processor / memory at most | 1.1 % of one core / 19.9 MB | — | measured |
| History, half of the values changing every second | 44.4 MB per hour | 109.4 | — |
| External dependencies | 0 | 0 | — |

## New decisions
- D-043: packed history · D-044: web UI by `tsc` alone, `dist` committed

## Risks and open questions
- One minute of load is no long run; days of running are not tested.
- No real device has been read → only the user can decide when and where (D-007).
- Modbus RTU on a serial port is open; a TCP gateway works.
- Phase 4/06 needs a decision: may the server listen on a network, and how?

## Next
- phase-4/01 shell, 02 live screens, 03 alarms
- Needed from the user: nothing before phase-4/06
