# stationowl progress report — 2027-01-02 — phase 13 phase end

## Summary
One line in the plant now gives a report of each day or month: what stands out, energy, alarms, hours and starts of machines,
devices that did not answer, and chosen values. It is read on a page, on paper, as a command, as CSV and by agents. A month
calculated by hand comes out of it. Measuring found a server that took 4 GB at its start; it now takes 34 MB.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 13/01 figures | f9ded03 | what a day was like, out of what is recorded, and what nobody saw |
| 13/02 words | fc87e92 | `report DAILY "Daily report" each day values MV/E0/P` |
| 13/03 written | 2ce245f | the server closes each day in a thread of its own and keeps its figures without an end |
| 13/04 read | d039c34 | page, A4 paper, command, API, CSV, tool for agents |
| 13/05 phase end | this push | a month by hand, load while a large day is closed |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / browser tests | 360 / 25, green | 334 / 24 | green |
| A month of the factory with a stop, an outage and alarms, against the sum by hand | a feeder of 100 kW: 73,898 of 73,900 kWh | — | equal |
| Modbus, 5,000 tags at 1 s: CPU / memory peak / delay | 1.1 % / 29.7 MB / 69 ms | 0.9 % / 27.7 MB / 68 ms | 5,000 |
| The same while a day of a gigabyte is closed: late scans / CPU / memory peak / delay | 0 of 480 / 15.8 % / 34 MB / 69 ms, done after 15 s | 0 of 480 / 15.9 % / 4,159 MB / 71 ms | none late |

One run each. Of 12 mistakes made on purpose the first tests missed 6 (found now).

## Risks and open questions
- A server that started over a large day held all of it in memory (since phase 3). Corrected; only the measurement guards it.
- A curve over a day of a gigabyte takes 0.6 s. No midnight was waited for: the day before is closed after a start.
- Figures of 5,000 measures take about 55 MB a year. Safari was not tried, nor a real printer.

## Next: the user chooses
| Candidate | Size | What it needs |
| --- | --- | --- |
| A real device, reading (recommended) | 1 to 2 steps | a device or its gateway, its manual, and values that are known |
| Maintenance by running hours and starts (recommended without a device) | 2 to 3 steps | nothing from outside; the figures of the days are there |
| OPC UA, reading | 6 to 8 steps | yes to `async-opcua` (MPL-2.0, 144 crates, async), or longer with our own code |
| IEC 60870-5-104 / IEC 61850 | 5 to 8 steps or more | the point list of a grid operator, or the SCL file of a real relay |
| MQTT with commands, or reports by mail | 2 to 4 steps | a decision: D-072, D-103 and D-123 say no so far |
