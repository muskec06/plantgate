# stationowl progress report — 2027-01-02 — phase 12 interim

Raw data: `python3 scripts/progress.py`.

## Summary
Energy is counted, kept without an end and reported. A switchboard tells who took how many kWh, by hour, day, shift, tariff
or month, what hangs on what, and what no meter measured. Killed at any moment, the server counts nothing twice. Only the
page in the browser is missing.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 12/01 amounts | 959a7aa | kWh from counters or power in quarters of an hour, with gaps told and not filled |
| 12/02 calendar | c58456d | local time with the EU summer time, shifts, tariffs, counters of what is given |
| 12/03 kept | 99e0032 | files of a month, chained by hashes; a state that makes a crash harmless |
| 12/04 report | this push | `stationowl energy`, `/api/energy`, a tool for agents |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 330 / green | 295 / green | green |
| A year of 50 meters on disk / read | 12 MB / 0.2 s | — | — |
| States of a disk tried after a kill | more than 80, none counted twice | — | none |
| Feeders and rest against the intake, example, 1 h | equal to 1e-6 | — | equal |
| hydraulic-unit: source lines / tags / alarms | 58 / 17 / 15 | 58 / 17 / 15 | <60 |

## New decisions
- D-119: quarters of an hour in UTC; a gap stands apart; a step that cannot be is a new beginning.
- D-120: local time, shifts and tariffs in the plant; a night belongs to the day on which it begins.
- D-121: amounts go into a numbered state first and into the file afterwards.
- D-122: what hangs on what follows from the connections; the difference is shown as not measured.

## Risks and open questions
- No real meter was read → the first real device waits for the user.
- A counter without a known power counts one wrong high reading → write `range` of its power or `rated`.
- A counter with large steps puts a whole step into one quarter → seen only in reports by the hour.

## Next
- 12/05 the page with bars, table and CSV; 12/06 a simulated week and the end of the phase.
- Needed from the user: none.
