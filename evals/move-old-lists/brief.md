# From the lists of the old system

The old control room of a cold water plant is replaced. Write the plant as stationowl text into
`plant.plant`. What is left of the old system is `tags-old.csv`, `alarms-old.csv` and `letters.md`,
the letters since the lists were printed. A letter is right against a list, and a later letter
against an earlier one.

## What there is
**Unit CH**, production (water): the return header feeds two primary pumps P1 and P2; each pumps
60 m3/h at 2 bar through its own chiller, E1 and E2, into the buffer tank T1 of 20 m3.

**Unit DI**, distribution (water): two pumps P3 and P4, 80 m3/h at 4 bar each, one on duty and one
standing by. They keep the pressure DI/PT1 by themselves, on below 2.5 bar, off at 4 bar. They draw
from T1 and deliver through the filter F1, the flow meter M1, the valve V1 and the halls (a
heat exchanger X1) back to the return header.

## How the lists are read
- Old numbers 101 to 199 are in the unit CH, 201 to 299 in DI. The last digit stays:
  `TT-102` is CH/TT2, `PT-201` is DI/PT1. `II-` is I and `HR-` is H. Pumps P-101, P-102, P-203, P-204
  are P1 to P4; `P-101.RUN` is CH/RUN1, `P-203.FLT` is DI/FLT3. `F-201.DP` is DI/DP1.
- The addresses are the ones printed by the old system: 3xxxx an input register, 4xxxx a holding
  register, 1xxxx a discrete input, and the first of each kind has the number 1. Its bits count from 1 too.
- A measured value runs in a straight line from the raw to the real limits. INT is a signed register,
  UINT an unsigned one, UDINT two registers, unsigned, with the high word first.
- stationowl knows bar and m3/h, not kPa and l/s. The range of a measure is the real one, in the new
  unit; where the raw value begins above 0, the range still begins at the real lower limit.
- RUN has the values stopped, running; FLT normal, fault; DP clean, clogged.
- Spare lines, and alarms that are switched off, are not taken over. Priority 1 is urgent, 2 high,
  3 medium, 4 low. Delays are in milliseconds.

Every element, signal and alarm has an English text. Choose deadbands where they are needed.
`stationowl check` must end without warnings and `stationowl review` without findings.
