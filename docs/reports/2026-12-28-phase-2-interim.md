# plantgate progress report — 2026-12-28 — phase 2 interim

## Summary
The process screens are derived from the plant text: which screens there are, where everything
stands, how the pipes run, and the drawing as SVG with simulated values, in light and dark. All
screens of the three examples are free of overlaps by an automatic check.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 01-screens-and-scene | 83c3b45 | One screen per unit, an overview, frames, tiles, tables |
| 02-placement, 03-routing | fad5e31 | Columns along the flow, one track per pipe, quality check |
| 04-symbols-and-svg | see STATUS | 14 own symbols, SVG, `plantgate render --at` |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 89 / green | 72 | green |
| Faults / crossings on the example screens | 0 / 0 | — | 0 / low |
| Random plants drawn without a fault (once by hand / in every test run) | 6000 / 300 | — | all |
| External dependencies | 0 | 0 | — |

## New decisions
- D-033: passes and tracks instead of a path search · D-034: quality from the scene
- D-035: light is running, dark is stopped, colour only for alarms

## Risks and open questions
- The look is judged from pictures by the author of the code only → the user should look at the
  screens (`plantgate render examples/hydraulic-unit --at 60`).
- Long chains give wide screens (a pump station is 2.6 times wider than high) → no wrapping yet.

## Next
- 05 text, values and hints, 06 phase 3 plan
- Needed from the user: an opinion on the screens
