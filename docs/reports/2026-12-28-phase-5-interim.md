# plantgate progress report — 2026-12-28 — phase 5 interim

## Summary
A change to a plant can now be judged before it is made: `review` tells what is unwise, `verify`
runs the written requirements in the simulator, and `plan` tells what a changed model means, also
against the plant that a server runs at that moment. Nothing takes a change over yet; that is step 04.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 01-rules | 2f599ac | `plantgate review`: ten rules, exceptions stand in the model with their reason |
| 02-requirements | 812d74e | `plantgate verify`: requirements beside the plant, run in the simulator |
| 03a-plan | 3c1c030 | `plantgate plan`: consequences first, renamed tags found by their address |
| 03b-plan-running | this push | The same against a running server, active alarms first, `--csv` |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 140 / green | 134 | green |
| hydraulic-unit: requirements met | 12 of 12 | — | all |
| Findings of `review` in the examples | 0 | 15 before step 01 | 0 |

The load of the runtime was not measured again; phase 5 has not touched the collector.

## New decisions
- D-049: `review` is apart from `check`; an exception needs a reason
- D-050: requirements use the lines of a scenario, each from a plant at rest
- D-051: a tag at the same place of the same device is told as renamed
- D-052: the server listens on 127.0.0.1 only (decided by the user)

## Risks and open questions
- Never tried against a real device, only against the simulator (D-007).
- The thresholds of `review` are our own and no standard → the user's opinion is welcome.
- Requirements are met by the simulated plant; that says nothing about the real one.

## Next
- 04 apply, 05 revisions, 06 phase 6 plan
- Needed from the user: none
