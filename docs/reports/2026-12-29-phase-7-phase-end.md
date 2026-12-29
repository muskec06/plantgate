# plantgate progress report — 2026-12-29 — phase 7 phase end

## Summary
Phase 7 is finished in the scope that the owner set: a person with a permission of their own switches an
equipment of the simulated plant, from the page or a terminal, and sees whether it happened. No real
device was commanded or even read, and there is no way to write to one. Every planned phase is now
worked off; what is left needs a decision of the owner.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 05-page | 82b4035 | Commands on the faceplate, through a commander that asks for the password itself |
| 06-phase-end | this push | Report, history, STATUS; the page is quiet before it signs out (CI found it) |

(Steps 00–03 and 04–04d: the two interim reports of 2026-12-29.)

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 201 / green | 197 | green |
| Browser tests, in Chromium, Firefox and WebKit | 17 / green | 14 | green |
| hydraulic-unit: source lines / tags / alarms | 58 / 17 / 15 | 58 / 17 / 15 | <60 |
| 5,000 tags at 1 s: CPU of one core / memory | 0.9 % / 22.7 MB | 1.0 % / 22.8 MB | 5,000 |
| Agent runs: pass rate, tokens | not measured | — | phase-6/04b |

## New decisions
- D-089: the web server only carries questions; the commander looks at everything itself
- D-090: `simulated.txt` says where the simulator answers; no commands in a narrow window

## Risks and open questions
- An open faceplate keeps the permission alive for up to 13 hours → shorten it before a real device.
- "One command at a time" holds within one data folder, not for a panel in the field → the PLC decides.
- The simulator does what it is told; how a real machine is late or refuses was never seen.
- The acceptance of phase 6 is still **not met**: agents were not measured (04b).

## Next
- Nothing can be begun without a decision of the owner; STATUS lists what waits.
- Needed from the user: one of phase-6/04b (models, account, budget), the release (docs/RELEASE.md), a
  first real device to read, or a later phase of docs/PROJECT.md §5
