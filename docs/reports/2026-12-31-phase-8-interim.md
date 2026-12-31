# stationowl progress report — 2026-12-31 — phase-8 interim

## Summary
The product has a new name, a page to try it on, and two new kinds of test before a first real device: noise on
the Modbus line, and every short story of alarms and commands. Neither found a mistake in the product. Trying
the tests themselves with mistakes made on purpose showed that their first versions were too lenient.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 8/release-talk | 36fcf60 | Nobody gets 0.1 yet; the playground is a page of the repository |
| 8/new-name | 3df05bf | `stationowl` instead of `plantgate`, which another product has; old data folders are read |
| 8/07-line-noise | 6bc0a75 | Spoiled frames against the frame code, the client and the simulated devices |
| 8/08-short-stories | this push | All sequences of 6 events of an alarm and of 5 events of a command |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 208 / green | 201 | green |
| Noise: cases in check.sh, once by hand | 150,300, 6,012,000 | — | no panic |
| Stories in check.sh: alarm, command | 1,771,561, 1,113,879 | — | no rule broken |
| Mistakes made on purpose that are found: noise, stories | 8 of 8, 12 of 12 | — | all |

Load, `check` time and agents were not measured again. The older tests found the 12 mistakes in the alarm engine
and the desk too; what the stories add is that nobody has to think of the case first.

## New decisions
- D-095: no 0.1 for others for now, a page for the playground · D-096: the name · D-097: the repository keeps its

## Risks and open questions
- No real device was ever read → the owner chooses one; reading only.
- The name was searched on the web only → a trade mark attorney, before anything is given to anybody.
- Stories longer than 7 events are not told, and nothing here is a proof or a certificate (D-010).

## Next
- 8/09-one-clock: clippy refuses the system clock where output is derived
- Needed from the user: a first real device (reading only), or a later phase
