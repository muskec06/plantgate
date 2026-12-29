# plantgate progress report — 2026-12-29 — phase 7 interim

## Summary
A command can be written in the model, held back by conditions, selected, confirmed, sent to the
built-in simulator and seen to work, or told as failed. The program that serves the plant still
cannot write; a second one, which only a person with a permission can use, does. No real device was
commanded, and none can be: every address that is not this computer, and everything that does not
answer as our simulator, is refused.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 00-scope | 738f8a1 | The owner's four answers are decisions D-070 to D-073 |
| 01-model | 7827cfb | Commands and conditions in the language, checked and listed |
| 02-commander | a20572b | `plantgate-command`, the only program with a writing frame, and a permission per person |
| 03-select-confirm | f0973b3 | Typed twice within 20 s, conditions looked at twice, the state looked at for 15 s |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 186 / green | 168 | green |
| hydraulic-unit: source lines / tags / alarms | 58 / 17 / 15 | 49 / 17 / 15 | <60 |
| Commands in the example / held by conditions | 8 / 3 | — | — |

The load with 5,000 tags was not measured again; the reading side did not change.

## New decisions
- D-070 to D-073: the owner's scope · D-074, D-075: a block of its own, a visible effect
- D-076 to D-079: a program of its own, `reset` in the simulator, "who are you", the list of people
- D-080 to D-082: times, values that cannot be true, one process at a time

## Risks and open questions
- Nothing is written down yet about who commanded what → step 04.
- One command at a time holds for people who use the same data folder on one computer, not for a
  panel in the field → the PLC decides there; to be said again before a real device is discussed.
- hydraulic-unit is near the target of 60 lines → its commands are 5 rows, no more are needed.

## Next
- 04 journal and `verify`, 05 the page, 06 phase end
- Needed from the user: phase-6/04b (models, account, budget); the release (docs/RELEASE.md)
