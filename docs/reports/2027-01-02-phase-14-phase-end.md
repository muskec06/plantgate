# stationowl progress report — 2027-01-02 — phase 14 phase end

## Summary
One line in the plant says what has to be done on a machine after hours, starts or months. The server counts how much of it is
used up, a person writes down when it was done, and page, faceplate, reports, command and agents say what is due. A year
calculated by hand comes out of it. Services keep a year of figures in memory: 5,000 tags with 416 services take 90 MB, not 29.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 14/01 words | 2dbb511 | `service GREASE "Grease the bearings" on P1 every 2000 h or 5000 starts or 6 months` |
| 14/02 counted | f9777b0 | how much is used up, and chained entries of who did it when; command |
| 14/03 page | f36f007 | page, faceplate, entering and taking back, reports, tool for agents |
| 14/04 phase end | this push | a year by hand, answers and load with a year of 5,000 tags |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / browser tests | 369 / 26, green | 360 / 25 | green |
| A year of the factory, ten days of it not seen: hours, closings, days, and the day each became due | equal to the sum by hand | — | equal |
| Modbus, 5,000 tags at 1 s: CPU / memory peak / delay | 1.5 % / 30.2 MB / 79 ms | 1.1 % / 29.7 MB / 69 ms | 5,000 |
| The same with a year of days and 416 services: memory / its peak / late scans | 90 MB / 153 MB / 0 of 480 | — | none late |
| Services, first time / again; report of a day / a month | 530 / 51 ms; 595 / 688 ms | 888 / 46 ms; 1,002 / 1,093 ms before only wanted tags were copied | — |
| The same while a day of a gigabyte is closed: late scans / CPU / memory peak / delay | 0 of 480 / 25.1 % / 32.3 MB / 74 ms | 0 of 480 / 15.8 % / 34 MB / 69 ms | none late |

One run each, on a slower processor than last time (2.1 instead of 2.3 GHz).

## Risks and open questions
- Time and memory of services grow with every year that is kept (0.5 s and 60 MB above); sums of closed months would end that.
- 14/03 was red in Firefox and WebKit: a test counted rows before the server had answered. Corrected here; main stayed as it was.
- The hours are as good as the days that were seen: what nobody saw is told as "at least". Safari and a printer were not tried.

## Next: the user chooses
| Candidate | Size | What it needs |
| --- | --- | --- |
| A real device, reading (recommended) | 1 to 2 steps | a device or its gateway, its manual, and values that are known |
| Replay of an incident: a past hour on the screens (recommended without a device) | 2 to 3 steps | nothing from outside; the history is there |
| OPC UA, reading | 6 to 8 steps | yes to `async-opcua` (MPL-2.0, 144 crates, async), or longer with our own code |
| IEC 60870-5-104 / IEC 61850 | 5 to 8 steps or more | the point list of a grid operator, or the SCL file of a real relay |
| MQTT with commands, or reports by mail | 2 to 4 steps | a decision: D-072, D-103 and D-123 say no so far |
