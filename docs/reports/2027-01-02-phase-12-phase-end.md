# stationowl progress report — 2027-01-02 — phase 12 phase end

Raw data: `python3 scripts/progress.py`.

## Summary
A plant now tells how much energy each feeder took, by hour, day, month, shift and tariff, and what no meter measured: as
a command, in the browser, as CSV and as a tool for agents. A week calculated by hand comes out of file and report. It only
reads and is no meter for billing. No real meter has been read yet.

## Completed steps (since the interim report)
| Step | Commit | One sentence |
| --- | --- | --- |
| 12/05 page | f4d2432 | bars of a day, week, month or year, divided by shift or tariff, and a table of what hangs on what |
| 12/06 phase end | this push | a week by hand, load again, shifts told in the plant's second language |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / browser tests | 334 / 24, green | 295 / 23 | green |
| A week, one meter and two feeders with shifts, against the sum by hand | within 1 kWh of 13,640 | — | equal |
| The factory for a week: a feeder of 224 kW in the 40 hours of a shift | 8,960.0 kWh | — | 8,960 |
| Modbus, 5,000 tags at 1 s, 416 energy counters: CPU / memory peak / delay | 0.9 % / 27.7 MB / 68 ms | 1.0 % / 27.9 MB / 72 ms | 5,000 |
| A year of 50 meters on disk / read | 12 MB / 0.2 s | — | — |

One run each. Of 10 mistakes made on purpose in the report the first tests missed 4 (found now).

## Risks and open questions
- Looking at the page showed what no test had: shifts stood in English on the Turkish page. Corrected and tested.
- The loads of the simulator are constant; the week by hand has its own.
- A counter without a known power counts one wrong high reading; one with large steps puts a step into one quarter.
- Holidays and prices are left out (D-118); a holiday counts as the day of the week it is.

## Next: the user chooses
| Candidate | Size | What it needs |
| --- | --- | --- |
| A real device, reading (recommended) | 1 to 2 steps | a device or its gateway, its manual, and values that are known |
| Reports that write themselves: a day, a month, as a page to print (recommended without a device) | 3 to 4 steps | nothing from outside; kept in the folder, sent nowhere |
| OPC UA, reading | 6 to 8 steps | yes to `async-opcua` (MPL-2.0, 144 crates, async), or longer with our own code |
| IEC 60870-5-104 / IEC 61850 | 5 to 8 steps or more | the point list of a grid operator, or the SCL file of a real relay |
| MQTT with commands | 3 to 4 steps | a decision on safety: D-072 and D-103 say no so far |
