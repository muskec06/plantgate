# plantgate progress report — 2026-12-28 — phase 8 interim

## Summary
plantgate can be saved, installed, run as a service or a container, and learned from a guide whose
commands are run by a test. Nothing is published. Phase 7 (commands) has not begun; it waits for the
user's answers about its scope.

## Completed steps (this period)
| Step | Commit | One sentence |
| --- | --- | --- |
| 01-backup | cfaeb7a | A running plant in one tar file, checked by its hashes, put back into a new folder |
| 02-package | e83d68d | A static program with a service; installed and removed in CI, with systemd and without |
| 03-docker | 400f6f9 | An image with the program only; tried in CI |
| 04-docs-site | this push | Seven guide pages with 30 commands, and static pages of all documents |

## Metrics
| Metric | Value | Previous | Target |
| --- | --- | --- | --- |
| Tests / status | 165 / green | 161 | green |
| Package / image | 1.5 MB / 7.2 MB | — | measured |
| Service on the CI machine: memory at most, 17 simulated tags | 2.8 MB | — | measured |
| `systemd-analyze security` | 1.3 of 10 (lower is better) | — | measured |
| Guide: commands that are run | 30 | — | all of them |

The load with 5,000 tags was not measured again; the reading side did not change.

## New decisions
- D-063: a plain tar file · D-064: one static archive, begins simulated
- D-065: an image without a system, network of the host · D-066: a guide that is tested

## Risks and open questions
- Package and image are for x86_64 Linux only, and were never tried with a real device.
- LICENSE lets nobody use the program; a release needs a decision about that.
- A backup is neither compressed nor encrypted; it holds the hashes of the passwords.

## Next
- 05 data of older versions, 06 all that the user needs to say yes or no to a release
- Needed from the user: phase-6/04b (models, account, budget), phase-7/00 (scope of commands),
  whether and where pages, playground and package are published
