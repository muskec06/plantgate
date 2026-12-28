# plantgate progress report — 2026-12-28 — phase 6 interim

## Summary
An AI agent can now work with plantgate: it gets the language on one page and the commands that only
look as tools, and nine tasks with an examiner say whether its work is right. No agent has been
measured yet; that costs money and waits for the user.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 01-mcp | e1e4660 | `plantgate mcp`: own server of the Model Context Protocol, nothing in it changes a plant |
| 02-language-card | 67c00d1 | `plantgate card`: a test takes every word from the source and finds it on the card |
| 03-tasks | f3aa25b | Nine tasks; good answers pass and damaged ones fail, in every check |
| 04a-runner | this push | `agent-run.py` with a budget, tested against a made-up service only |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 160 / green | 149 | green |
| Answers examined in every check | 39 | — | all as expected |
| Language card | 123 lines, see README | — | 150 lines at most |
| Agent runs: pass rate, tokens | not measured | — | step 04b |

The load of the runtime was not measured again; nothing in this period touches it.

## New decisions
- D-056: own protocol server · D-057: an agent only looks · D-058: the card and its test
- D-059: tasks are judged by a program · D-060: no request to a service without a budget

## Risks and open questions
- Commit 0c1d143 went to main with numbers in the README that were out of date (a script hid the
  failed check); corrected half a minute later in d1e265e, and the script stops there now.
- The briefs were tried by nobody but their author; one may leave out what is examined.
- The protocol server was tried with the official JavaScript clients by hand, not in the tests.

## Next
- 05 size against projects made by hand, 06 playground in the browser, 07 phase 7 plan
- Needed from the user: models, account and budget for 04b; whether revisions shall be signed
