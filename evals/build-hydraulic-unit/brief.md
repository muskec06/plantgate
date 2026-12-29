# Hydraulic unit and turbine: build the plant

Write the plant as stationowl text into `plant.plant`. There is nothing yet.

## What there is
**Unit HPU**, the hydraulic power unit (oil):
- An oil tank T1 of 800 l.
- Two equal main pumps P1 and P2, each 60 l/min up to 150 bar. They draw from the tank and take
  turns: one is on duty, the other one stands by. They keep the header pressure by themselves: on
  below 130 bar, off at 160 bar.
- Both pumps deliver through one pressure filter F1 into the pressure header.
- Four accumulators A1 to A4 of 50 l each hang on the header.
- Oil comes back through a return line and the return filter F2 into the tank.
- A cooling pump P3 (40 l/min, 5 bar) circulates oil from the tank through the oil cooler C1
  (10 kW) and back. It runs by itself: on above 45 C, off at 38 C.
- The main valve Y9 leads from the header to the three valves of the turbine.

**Unit TUR**, the turbine (oil):
- Servo valve SV1 moves the guide vane cylinder GV, servo valve SV2 the runner blade cylinder RB.
  Each passes 6 l/min at 120 bar and also leads to the return line of the HPU.
- The brake valve YB, closed in normal service, leads to the brake cylinder BR.

## Signals
One controller, Modbus TCP, 10.0.0.5:502, station 1. Raw values of measures with a scale are signed
16-bit integers.

| Signal | Meaning | Range | Address |
| --- | --- | --- | --- |
| HPU/PT1 | header pressure | 0..200 bar | input 0, scale 0.1 |
| HPU/PT2 | pressure before the pressure filter | 0..200 bar | input 1, scale 0.1 |
| HPU/LT1 | oil level | 0..100 % | input 2, scale 0.1 |
| HPU/TT1 | oil temperature | 0..90 C | input 3, scale 0.1 |
| TUR/GVP | position of the guide vanes | 0..100 % | input 4, scale 0.1 |
| TUR/RBP | position of the runner blades | 0..100 % | input 5, scale 0.1 |
| TUR/N1 | turbine speed | 0..600 rpm | input 6, scale 0.1 |
| HPU/H1, H2, H3 | running hours of P1, P2, P3 | 0..100000 h | input 10, 12, 14, unsigned 32 bit |
| HPU/RUN1, RUN2, RUN3 | P1, P2, P3: 0 stopped, 1 running, 2 fault | | input 20, 21, 22, unsigned 16 bit |
| HPU/OPEN | main valve: 0 closed, 1 open | | discrete input 0 |
| HPU/DP1, DP2 | filter F1, F2: 0 clean, 1 clogged | | discrete input 1, 2 |
| TUR/BRK | brake: 0 released, 1 applied | | discrete input 3 |

## Alarms
| Alarm | Priority | Delay |
| --- | --- | --- |
| header pressure below 120 bar | high | 2 s |
| header pressure below 100 bar | urgent | |
| header pressure above 170 bar | high | |
| oil level below 30 % | medium | 10 s |
| oil level below 15 % | urgent | |
| oil level above 90 % | medium | 10 s |
| oil temperature above 55 C | medium | |
| oil temperature above 65 C | high | |
| oil temperature below 10 C | low | |
| a pump in fault | high | |
| a filter clogged | medium | |
| turbine speed above 450 rpm | urgent | |

## Commands
Only these may be switched, over the same controller. Nothing else gets a command.

| Command | Address | Held back unless |
| --- | --- | --- |
| P1, P2 start | coil 0, 1 | oil level above 15 % and oil temperature above 10 C |
| P1, P2 stop | coil 2, 3 | |
| P1, P2 reset | coil 4, 5 | |
| Y9 open | holding register 100, value 1 | header pressure above 120 bar |
| Y9 close | holding register 100, value 2 | |

Choose deadbands where a value could chatter. Every element, signal and alarm has an English text.
`stationowl check` must end without warnings and `stationowl review` without findings. PT2 needs no
alarm.
