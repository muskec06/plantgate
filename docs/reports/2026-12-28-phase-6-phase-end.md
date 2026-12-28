# plantgate progress report — 2026-12-28 — phase 6 phase end

## Summary
Phase 6 is finished except for the recorded runs with real models (04b), which cost money and wait for
the user. An agent has the tools, the language on one page and tasks that a program judges; anybody can
try the language in a browser. Phase 7 is planned but not begun: its scope is a safety decision.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 05-benchmark | c5e16a1 | What is written against the same plant as lists and screens, by script |
| 06-playground | 3bcefa8 | Language, screens and simulator as WebAssembly on a static page; not published |
| 07-phase-7-plan | this push | Phase 7 as questions and six steps, phase 8 as six steps |

(Steps 01–04a: docs/reports/2026-12-28-phase-6-interim.md.)

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 161 / green | 160 | green |
| Browser tests | 12 / green | 11 | green |
| Pump station: words written / derived, equal units once | 348 / 996 | — | measured |
| Solar plant: the same | 367 / 1733 | — | measured |
| Playground, all files / compressed | 862 / 313 kB | — | measured |
| Agent runs: pass rate, tokens | not measured | — | step 04b |

## New decisions
- D-061: eight exported functions, a worker that is given up after 8 s
- D-062: phase 7 waits for answers, steps of phase 8 come first

## Risks and open questions
- The acceptance of phase 6 (agents build the plants, numbers recorded) is **not met** before 04b.
- The sizes compare plantgate with its own output, not with another product.
- The playground was tried in Chromium only.

## Next
- phase-8/01 backup, 02 package, 03 container image, 04 documentation
- Needed from the user: models, account and budget (phase-6/04b); the scope of commands
  (phase-7/00); whether the playground may be published
