# plantgate progress report — 2026-12-29 — phase 6 interim

## Summary
Two models of one maker have done the tasks for agents, without paid requests. Every run that counts
was right, also in five harder tasks, so the tasks do not tell the models apart. What they were good
for is the language: they showed that units of a template could not differ, and that `review`
overlooked a range. Both are mended.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 6/04b-runs | fa8efb0 | Nine tasks, each three times with two models, recorded from their transcripts |
| 6/08-hard-tasks | ad3aebb | Five harder tasks: a log, a price list, old lists, a long plant, five changes at once |
| 6/09-differences | ed464f1 | `use … device`, and any statement of a unit below `use` |
| 6/10-power-range | this push | R1013: more power can flow than the measure can show |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 201 / green | 201 | green |
| Agent eval: pass rate | 82 of 82 counted, 2 not counted | — | — |
| Agent eval: thousand tokens per task | 11 to 31 (README) | — | — |
| `shorten-wells`, words of the answers | 411 to 467 | 739 to 802 (before 09) | — |
| `change-solar-plant`, words of the answers | 485 to 500 | 607 to 645 (before 09) | — |

Load and `check` time were not measured again.

## New decisions
- D-091: built-in models, runs from transcripts · D-092: judged by what a plant is, not how it is written
- D-093: what stands below `use` is as at the end of the template · D-094: when R1013 is silent

## Risks and open questions
- All tasks pass → they show that the language can be used, not how good a model is; a harder kind would
  have to be one that the agent cannot verify by itself.
- Only one maker's models, and they saw this repository's rules → other makers need an account: the user decides.
- One agent damaged `/dev/null` of the container and repaired it → run agents in a container of their own.

## Next
- Nothing is planned; the user chooses from "Waits for the user" in STATUS.
- Needed from the user: the release (docs/RELEASE.md), a first real device (reading only), or a later phase
