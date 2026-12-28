# plantgate progress report — 2026-12-28 — phase 1 interim

## Summary
The simulator runs all three example plants: pressures, levels, heat, power and states follow
from the plant text, and scenarios with expectations make a run a test. An own, read-only Modbus
TCP server and client are ready. Serving the simulated plant over Modbus is the next step.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 01-fluid-network | 1895b21 | Pressures, flows and tank levels from the connections |
| 02-behaviour | a8b948f | Automatic pumps, heat, power, states |
| 03-scenarios | 26edb00 | `.scenario` files and `plantgate sim` |
| 04-modbus | see STATUS | Framing, server and client on the standard library |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 67 / green | 30 | green |
| hydraulic-unit: source lines / tags / alarms (from phase 0/04) | 48 / 17 / 15 | same | <60 / — / — |
| External dependencies | 0 | 0 | — |

## New decisions
- D-027: states follow the names of their values
- D-028, D-029: no writing frames in the Modbus crate; values saturate

## Risks and open questions
- Commit 1895b21 reached main with one failing test expectation, corrected in the next push;
  the step script now stops at the first failure.
- CI runs wait in GitHub's queue for many minutes → results are looked at later, not per step.
- The physics is plausible, not validated → never use it for sizing.

## Next
- 05 serve the simulated plant, 06 phase 2 plan
- Needed from the user: none
