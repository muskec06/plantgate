# plantgate progress report — 2026-12-28 — phase 4 interim

## Summary
`plantgate serve` now shows a page: live process screens, the alarm list with acknowledging and
shelving, a journal, a faceplate for every piece of equipment and trends of up to eight tags.
Nothing of it is drawn or configured by hand; all of it comes from the plant text.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 01-shell | 1aec422 | TypeScript page in the binary, units as a tree, light and dark, two languages |
| 02-live-screens | 80f77a7 | Only what has changed is sent and drawn; zoom, pan, way from unit to unit |
| 03-alarms | 6d6ad88 | Alarm list whose rows stay under the pointer, shelving, journal with search and CSV |
| 04-faceplates-trends | this push | Values, limits, sources and trends; a peak of one second shows in a day |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 129 / green | 129 | green |
| Browser tests | 8 / green | 0 | green |
| External dependencies in the binary | 0 | 0 | — |

## New decisions
- D-044: the TypeScript compiler alone, compiled files are committed
- D-045: the stream sends ready pieces of the drawing

## Risks and open questions
- Never tried against a real device, only against the simulator (D-007).
- Who acts is a name typed into the page until there is a sign-in (D-042); loopback only.
- The page was tested in Chromium only.

## Next
- 05 languages, 06 sign-in, 07 phase 5 plan
- Needed from the user before 06 ends: may the server listen on a network, and how (own TLS or
  behind a proxy)?
