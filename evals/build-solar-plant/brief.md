# Small solar plant: build the plant

Write the plant as stationowl text into `plant.plant`. There is nothing yet.

## What there is
- **Unit PV**, the field: 35 equal inverters of 50 kW (620 V), PV/INV01 to PV/INV35, all of them on
  one low-voltage busbar. Each inverter is a unit of its own with the inverter U in it.
- **Unit GRID**, the grid connection: a grid breaker Q1 between the busbar and the plant meter M1
  (400 V), which leads to the grid.

## Signals
The inverters are reached over Modbus TCP at 10.0.1.10:502: INV01 is station 1, INV02 station 2 and
so on. Input registers, 16 bit unsigned unless it says otherwise:

| Signal | Meaning | Range | Address |
| --- | --- | --- | --- |
| PAC | AC power | 0..55 kW | 0, scale 0.01 |
| E | energy so far | 0..10000 MWh | 1, unsigned 32 bit, scale 0.001 |
| UDC1 to UDC4 | voltage of the four strings | 0..1000 V | 3 to 6, scale 0.1 |
| IDC1 to IDC4 | current of the four strings | 0..30 A | 7 to 10, scale 0.01 |
| TMP | temperature of the inverter | -20..100 C | 11, signed, scale 0.1 |
| RUN | 0 off, 1 standby, 2 running, 3 fault | | 12 |

So the power of the seventh inverter is PV/INV07/PAC. The rest is at 10.0.1.20:502, station 1, input
registers as well:

| Signal | Meaning | Range | Address |
| --- | --- | --- | --- |
| PV/G1 | irradiance | 0..1500 W/m2 | 0, signed, scale 0.1 |
| PV/TA | air temperature | -30..60 C | 1, signed, scale 0.1 |
| GRID/P | power at the meter | -100..1750 kW | 10, signed 32 bit, scale 0.1 |
| GRID/E | exported energy | 0..1000000 MWh | 12, signed 32 bit, scale 0.1 |
| GRID/U | grid voltage | 0..500 V | 14, scale 0.01 |
| GRID/F | grid frequency | 45..55 Hz | 15, scale 0.01 |
| GRID/CB | breaker: 0 open, 1 closed, 2 tripped | | 20 |

## Alarms
| Alarm | Priority | Delay |
| --- | --- | --- |
| an inverter in fault | high | |
| an inverter above 80 C | medium | 60 s |
| the grid breaker tripped | urgent | |
| grid voltage below 360 V, above 440 V | high | 1 s |
| grid frequency below 49 Hz, above 51 Hz | high | |

The air temperature needs no alarm, and 35 equal frames on one screen are meant to be so. Choose
deadbands where a value could chatter. Every element, signal and alarm has an English text.
`stationowl check` must end without warnings and `stationowl review` without findings.
