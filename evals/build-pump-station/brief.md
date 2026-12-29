# Water pump station: build the plant

Write the plant as stationowl text into `plant.plant`. There is nothing yet.

## What there is
**Unit PS**, the pump station (water):
- A suction tank T1 of 200 m3 feeds the suction header.
- Three equal pump lines between the suction header and the discharge header. Each line is a unit
  of its own inside PS: PS/L1, PS/L2, PS/L3. A line has a suction valve VS, a pump P (45 kW,
  150 m3/h up to 7 bar) and a discharge valve VD.
- The pumps take turns, one on duty and the others standing by. They fill the high tank by
  themselves: on when its level LT2 falls below 60 %, off at 90 %.
- From the discharge header the water runs through the outlet flow meter FM1 into the high tank T2
  (500 m3, 5 bar at its connection), and from there through the supply valve V1 (220 m3/h at
  5 bar) and the supply flow meter FM2 to the town.

## Signals
Modbus TCP, 10.0.2.10:502, station 1. All registers are input registers, unsigned; 16 bit unless
it says otherwise.

| Signal | Meaning | Range | Address in line L1 |
| --- | --- | --- | --- |
| PS/L1/PT | pressure behind the pump | 0..16 bar | 0, scale 0.01 |
| PS/L1/I | motor current | 0..120 A | 1, scale 0.1 |
| PS/L1/H | running hours | 0..100000 h | 2, 32 bit |
| PS/L1/RUN | pump: 0 stopped, 1 running, 2 fault | | 4 |

L2 and L3 have the same signals, each 10 addresses further than the line before.

| Signal | Meaning | Range | Address |
| --- | --- | --- | --- |
| PS/LT1, PS/LT2 | level of the suction tank, of the high tank | 0..100 % | 100, 101, scale 0.01 |
| PS/PT1 | pressure of the discharge header | 0..16 bar | 102, scale 0.01 |
| PS/FT1, PS/FT2 | flow through FM1, FM2 | 0..600 m3/h | 103, 104, scale 0.1 |
| PS/V1P | supply valve: 0 closed, 1 open | | discrete input 0 |

## Alarms
| Alarm | Priority | Delay |
| --- | --- | --- |
| a pump in fault | high | |
| motor current above 95 A | medium | 5 s |
| suction tank below 20 % | high | 10 s |
| suction tank below 10 % | urgent | |
| high tank below 25 % | high | 10 s |
| high tank above 95 % | high | 10 s |
| discharge header above 12 bar | medium | |

The pressure behind a single pump needs no alarm. Choose deadbands where a value could chatter.
Every element, signal and alarm has an English text. `stationowl check` must end without warnings
and `stationowl review` without findings.
