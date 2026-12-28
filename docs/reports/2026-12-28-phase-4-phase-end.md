# plantgate progress report — 2026-12-28 — phase 4 phase end

## Summary
Phase 4 is finished but for one question to the user: the page shows screens, alarms, journal,
faceplates and trends of a running plant, in English and Turkish, and knows who acts. It answers
on this computer only.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 05-languages | 5c1b2cf | A text of the plant is translated once and holds everywhere |
| 06a-sign-in | 8f63c06 | Users with roles, Argon2id, sessions that end, all of it in the journal |
| 07-phase-5-plan | see STATUS | Six step files; 06b (network) moved to phase-5/00 |

(Steps 01–04: docs/reports/2026-12-28-phase-4-interim.md.)

## Metrics (load: results/load-test.json, simulated devices on the same computer)
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 134 / green | 129 | green |
| Browser tests | 10 / green | 8 | green |
| Scans in time, 5,000 tags on 8 devices | 480 of 480 | 480 of 480 | all |
| Memory at most | 23.0 MB | 19.9 MB | measured |
| External crates chosen / with theirs | 2 / 17 | 0 | permissive licences |

## New decisions
- D-046: translations belong to the text · D-047: users, argon2 and getrandom · D-048: sessions

## Risks and open questions
- Memory grew by 3 MB: the drawings of a second language and the page.
- No real device has been read; tested in Chromium only; one minute of load is no long run.
- The licence texts of the external crates must come with a binary that is given to others.

## Next
- phase-5/01 rules, 02 requirements, 03 plan
- Needed from the user: may the server listen on a network, and how (phase-5/00)?
