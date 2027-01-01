# stationowl progress report — 2027-01-01 — phase-11 interim

## Summary
A switchroom with transformers, feeders, drives and motors can be written, simulated and watched. The simulator shows
at the intake what the factory takes, and the screen shows which lines are live, dead, earthed or unknown. All of it is
simulated and only read; no real device was tried.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 11/01-quantities | b78dbad | kvar, kVA, power factor, distortion and reactive energy, as an energy meter tells them |
| 11/02-equipment | 183bc8f | Transformer, disconnector, earthing switch and drive, drawn as they stand |
| 11/03-loads | d97250c | Loads take power through transformers, couplers and rings |
| 11/04-live-lines | this push | Live, dead, earthed and unknown lines, in the page, the playground and as text |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 284 / green | 254 | green |
| Browser tests (Chromium) | 21 | 20 | green |
| Combinations of two feeders and a coupler | 125 of 125 right | — | all |
| 1,000 motors behind ten transformers, 600 s simulated | 2.3 s | — | — |

Load of the server, `check` time and agents were not measured again. In each step the first version of the tests
missed some of the mistakes made on purpose (3 of 16 in 11/03); they find them now.

## New decisions
- D-112: what phase 11 is · D-113: `pf` · D-114: switches that take no commands, position not known
- D-115: a network without voltage drop, and only with loads · D-116: when a line is called dead

## Risks and open questions
- Somebody could take a dashed line for permission to touch → the page says that it is no proof; no interlock.
- In 11/02 a closed earthing switch was not to be seen in dark colours; found by looking, corrected, tested now.
- The manners of real relays and meters are assumed → the first real device decides, reading only.

## Next
- 11/05-templates, 11/06-example, 11/07-phase-end
- Needed from the user: none now; a first real device whenever there is one
