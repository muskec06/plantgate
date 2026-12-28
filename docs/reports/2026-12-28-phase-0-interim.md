# plantgate progress report — 2026-12-28 — phase 0 interim

## Summary
The model, the `.plant` language, templates and the checks work, and three example plants say
real things in under 50 lines each. The first commands (check, stats, tags, alarms, explain) are
in place. Only the phase 1 plan is left in this phase.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 01-model-core | f586db8 | Model types, stable ids, builder and queries |
| 02-language-v0 | 90cf913 | Parser with located diagnostics, docs/LANGUAGE.md, golden tests |
| 03-resolve-and-check | 8e9ff69 | Templates, `set`, semantic checks, five commands |
| 04-example-plants | 087c567 | Three examples, README table from a script |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 30 / green | 3 | green |
| hydraulic-unit: source lines / tags / alarms (from phase 0/04) | 48 / 17 / 15 | — | <60 / — / — |
| 10 × 35 template plant: resolve time, debug build | 29 ms | — | <1 s |

## New decisions
- D-017 to D-019: alarm ids without the limit, no unit conversion, declared nodes
- D-020, D-021: one mistake per line, golden files; D-022, D-023: `set`, merged diagnostics

## Risks and open questions
- The language has only been used on invented plants → an engineer should read one example.
- Compliance words stay out of the repo; the limits in the examples are not advice.

## Next
- 05: phase 1 plan (simulator)
- Needed from the user: none
