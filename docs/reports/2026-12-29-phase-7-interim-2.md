# plantgate progress report — 2026-12-29 — phase 7 interim 2

## Summary
Commands have a journal, and before their buttons come to the page the owner wanted the page to look
like a finished product. It has a calm look with a shape for every alarm priority, motion that is
shown only where the values prove a flow, and large values chosen from the alarms in the model. The
most important finding: a shelved alarm marked its equipment for one step (04b); 04c mended it.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 04-audit | 8c600d8 | `commands.log`: who commanded what, each line chained to the one before |
| 04b-look | ac45238 | One set of colours, a shape for every priority, equipment marked with its value |
| 04c-motion | cf199b7 | Flows, rotors and unacknowledged alarms move; one switch stops them |
| 04d-cards | 52c9d0c | Large values beside a screen, the odd one among equal units, a picture for the README |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 197 / green | 186 | green |
| hydraulic-unit: source lines / tags / alarms | 58 / 17 / 15 | 58 / 17 / 15 | <60 |
| 5,000 tags at 1 s: CPU of one core / memory | 1.0 % / 22.8 MB | 0.9 % / 22.0 MB | 5,000 |
| Browser main thread, hydraulic-unit: motion on / off | 6.4 % / 1.0 % | — | — |

## New decisions
- D-083, D-084: the journal of commands · D-085, D-086: the look, and what may move
- D-087: a flow is shown only where it is proven · D-088: which values are large, what is "odd"

## Risks and open questions
- "Odd" means a tenth of the range from the middle one: our own number, not tried on a real plant.
- Card and drawing are read by two ways and can differ for up to a second.
- Nobody but the owner has seen the look; operators have not been asked.

## Next
- 05 the page with command buttons, 06 phase end
- Needed from the user: phase-6/04b (models, account, budget); the release (docs/RELEASE.md)
