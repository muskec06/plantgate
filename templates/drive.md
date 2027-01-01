# Drive (frequency converter)

Modbus TCP, input registers (function 4), station 1. **The addresses are our own and belong to no product.** They count
from 0, as on the wire. Write those of your device into the rows below `source`; how to read a manual for that and how
to compare the values stands in `docs/guide/8-first-device.md`.

| Address | Value | Type | Scale | What it is |
| --- | --- | --- | --- | --- |
| 0 | RUN | u16 | 1 | 0 stopped, 1 running, 2 fault |
| 1 | F | u16 | 0.01 | frequency at the motor, Hz |
| 2 | N | u16 | 1 | speed of the motor, rpm, as the drive calculates it |
| 3 | I | u16 | 0.1 | current of the motor, A |
| 4 | P | u16 | 0.1 | power, kW |
| 5 | TH | i16 | 0.1 | temperature of the heat sink, °C; 8000h: no sensor |
| 6 | H | u32 | 1 | running hours |

## What goes wrong most

- **A status word of bits.** Most drives send one word with a bit each for ready, running and fault. Then write a state
  for each: `state FAULT on D values no, yes` and `FAULT input 0 bit 3`.
- Holding registers (`holding`, function 3) instead of input registers.
- Speed in percent of the rated one: `measure speed` with `scale` from the plate of the motor.

A drive that stands still is no gap in the line: behind it the line is unknown, not dead.

The motor is not a part of the device: below `use DRIVE as D1` write `motor M1 rated 30 kW from D`.
