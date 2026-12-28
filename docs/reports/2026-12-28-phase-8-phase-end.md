# plantgate progress report — 2026-12-28 — phase 8 phase end

## Summary
Release 0.1 is ready to be decided on, not released: nothing is published and the version is still
0.0.1. Since the interim report plantgate was tried against others: a foreign Modbus implementation,
a reader who knew nothing, other browsers, damaged texts. The reader found the most.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 05-upgrade | 3a2684b | Data folders have a version; a kept one of today must stay readable |
| 05b-other-modbus | eb196a7 | 18 values of every type read from pymodbus, its client reads ours; no mistake found |
| 05c-newcomer | 3aafad0 | 17 places where a newcomer stumbled; the guide's first plant had a word that did nothing |
| browsers | 4f89048 | Firefox and WebKit: Enter with suggestions, Escape, and the address while dragging corrected |
| 06-release | this push | docs/RELEASE.md: ready, missing, and what the owner decides |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 168 / green | 165 | green |
| 5,000 tags, one minute: CPU / memory at most | 0.9 % of a core / 23.6 MB | — | 5,000 |
| 5,000 tags, 25 minutes: scans / late / memory growth | 12,000 of 12,000 / 0 / none | — | measured |
| Damaged texts without a crash | 300 in every check, 24,000 tried once | — | all |
| Browsers | Chromium, Firefox, WebKit in CI | Chromium | measured |

## New decisions
- D-067: version of data folders · D-068: tested against pymodbus · D-069: numbers without effect

## Risks and open questions
- **No real device was ever read**, and no agent run with a real model was measured.
- The newcomer was an agent, not a person; WebKit on Linux is not Safari on a Mac or a telephone.
- One minute of 5,000 tags is a second process on the same computer, without a network.
- LICENSE lets nobody use the program; a release needs an answer to that first.

## Next
- Phase 7 (commands) begins after the answers in docs/steps/phase-7/00-questions.md.
- Needed from the user: those answers, phase-6/04b (models, account, budget), and the table
  "The owner decides" in docs/RELEASE.md.
