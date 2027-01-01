# Transformer monitor

Modbus TCP, input registers (function 4), station 1. **The addresses are our own and belong to no product.** They count
from 0, as on the wire. Write those of your device into the rows below `source`; how to read a manual for that and how
to compare the values stands in `docs/guide/8-first-device.md`.

| Address | Value | Type | Scale | What it is |
| --- | --- | --- | --- | --- |
| 0 | TO | i16 | 0.1 | temperature of the oil at the top, °C; 8000h: no sensor |
| 1 | TW | i16 | 0.1 | temperature of the winding, °C; 8000h: no sensor |
| 2 | GAS | u16 | 1 | gas relay: 0 normal, 1 alarm, 2 trip |

## What goes wrong most

- **The limits are examples.** Those of your transformer stand in its papers: `set TO/high limit 90 C`.
- The temperature of a winding is often calculated from oil and current, not measured.
- A dry transformer has neither oil nor a gas relay: take `TO`, `GAS` and their alarms out of your copy.
- `rated`, `voltage` and `secondary` stand on the plate: `set T rated 1600 kVA`.

The gas relay trips the breaker by itself. stationowl only shows that it has.
