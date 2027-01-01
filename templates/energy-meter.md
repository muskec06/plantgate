# Energy meter

Modbus TCP, input registers (function 4), station 1. **The addresses are our own and belong to no product.** They count
from 0, as on the wire. Write those of your device into the rows below `source`; how to read a manual for that and how
to compare the values stands in `docs/guide/8-first-device.md`.

| Address | Value | Type | Scale | What it is |
| --- | --- | --- | --- | --- |
| 0 | U12 | f32 | 1 | voltage between L1 and L2, V |
| 2 | U23 | f32 | 1 | between L2 and L3 |
| 4 | U31 | f32 | 1 | between L3 and L1 |
| 6 | I1 | f32 | 1 | current in L1, A, with the ratio of the transformers in it |
| 8 | I2 | f32 | 1 | in L2 |
| 10 | I3 | f32 | 1 | in L3 |
| 12 | P | f32 | 1 | power of all phases, kW; below 0 is fed back |
| 14 | Q | f32 | 1 | reactive power, kvar; inductive above 0 |
| 16 | S | f32 | 1 | apparent power, kVA |
| 18 | PF | f32 | 1 | power factor with the sign that the device gives it |
| 20 | F | f32 | 1 | frequency, Hz |
| 22 | THD | f32 | 1 | distortion of the voltage, the worst phase, % |
| 24 | E | u64 | 0.001 | energy taken, sent in Wh, shown in kWh |
| 28 | EQ | u64 | 0.001 | reactive energy, sent in varh, shown in kvarh |

## What goes wrong most

- **The ratio of the current transformers.** Some devices send what flows in the secondary circuit: then `scale` is the
  ratio, 40 for 200/5 A, for currents and for power.
- **The order of the words.** `order cdab` when the low word comes first; `stationowl read <path> --raw <tag>` shows both.
- **W instead of kW**: `scale 0.001`.
- **The sign of the power factor** means the direction on one device and inductive or capacitive on another.

The meter sits in a cable: `connect T1/T to E1/M`, `connect E1/M to BB`. The ranges suit a feeder of 500 kW; others are
set where the template is used: `set P range -1600..1600 kW`.
