# plantgate progress report — 2026-12-28 — phase 5 phase end

## Summary
Phase 5 is finished: a change is reviewed, tested against written requirements, planned against the
running plant and then taken over by it without a gap, by an admin and with a reason. Every plant
that ran is kept, and a file that was changed later is found.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 04-apply | d48e6bf | `plantgate apply`: the server goes on with a changed plant; `--back` returns |
| 05-revisions | 8b7f15f | Revisions and history chained by hashes, a page with every change |
| 06-phase-6-plan | see STATUS | Seven step files for phase 6 |

(Steps 01–03: docs/reports/2026-12-28-phase-5-interim.md.)

## Metrics (simulated devices on the same computer; results/load-test.json, change-test.json)
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 149 / green | 140 | green |
| Browser tests | 11 / green | 10 | green |
| Scans in time, 5,000 tags on 8 devices | 480 of 480 | 480 of 480 | all |
| The same with 20 changes in 50 s | 400 of 400 | — | all |
| Memory at most, without / with changes | 23.5 / 57.0 MB | 23.0 / — | measured |

## New decisions
- D-053: the last applied revision runs after a restart · D-054: revisions as text files
- D-055: a chain of hashes, no signatures, nothing is called signed

## Risks and open questions
- One test failed once in CI on the development branch (a port was taken by another test); its
  choice of ports was corrected in 05.
- Who can write into the data folder can write a whole new chain; only a hash kept elsewhere shows it.
- No real device has been read; tested in Chromium only; one minute of load is no long run.

## Next
- phase-6/01 MCP server, 02 language card, 03 tasks with an examiner
- Needed from the user: models, account and budget for phase-6/04; whether signatures are wanted
