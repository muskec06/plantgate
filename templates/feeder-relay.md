# Protection relay of a feeder

Modbus TCP, input registers (function 4), station 1. **The addresses are our own and belong to no product.** They count
from 0, as on the wire. Write those of your device into the rows below `source`; how to read a manual for that and how
to compare the values stands in `docs/guide/8-first-device.md`.

| Address | Value | Type | Scale | What it is |
| --- | --- | --- | --- | --- |
| 0 | POS | u16 | 1 | position of the breaker: 0 on its way, 1 open, 2 closed, 3 the contacts contradict each other |
| 1 | TRIP | u16 | 1 | 0 ready, 1 the protection has tripped and was not reset |
| 2 | I1 | u16 | 0.1 | current in L1, A |
| 3 | I2 | u16 | 0.1 | in L2 |
| 4 | I3 | u16 | 0.1 | in L3 |
| 5 | P | i16 | 0.1 | power, kW; below 0 is fed back |

## What goes wrong most

- **The words of the position.** Many relays send two contacts as two bits. Their order differs: some say 1 for closed
  and 2 for open. Change the order of the words after `values`, and look at the breaker while you compare.
- Relays often speak IEC 61850 or IEC 60870-5-103 and Modbus only with a module; stationowl needs Modbus.

Only the position decides whether the line behind the breaker is drawn live or dead; a fault of the contacts makes it
unknown. That is a picture and no proof. Protection, its settings and interlocks stay in the relay; this template has no
commands.

The feeder begins at a busbar and ends at a load: below `use FEEDER as F1` write `connect BB to Q` and
`motor M1 rated 30 kW from Q`.
