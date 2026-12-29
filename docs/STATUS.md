# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** none; the user chooses from "Waits for the user"
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-29-phase-6-interim.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6, 7

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | done |
| 4 | Web UI | done |
| 5 | Requirements, rules, safe change | done |
| 6 | Agent tooling | done |
| 7 | Commands | done, simulator only |
| 8 | Release 0.1 | ready; publishing waits for the user |

## Waits for the user

| Step | Question |
| --- | --- |
| [release](RELEASE.md) | no 0.1 for others for now (D-095); open: a trade mark attorney looks at the name; the repository gets the name `stationowl` (docs/RELEASE.md) |
| a first real device | which one, reading only; values that are known to compare with |
| a later phase | which part of "Later" in docs/PROJECT.md §5, if any; commands to a real device are a decision of their own (D-072) |

## Latest handoff notes

### phase-8/new-name — done (this push)
- What exists: everything is called `stationowl`; `BEFORE` in `format.rs` and `record.rs` and `read` in stationowl-revisions still know data folders written under `plantgate`.
- Next step will use: `stationowl-<area>` crates, binary `stationowl`, `STATIONOWL_PASSWORD`.
- Run: `cargo run -q -p stationowl-cli -- --help`
- Decision: D-096. History, reports, step files and older decisions keep the old name.
- Open: the owner renames the repository; then change the addresses with `muskec06` in them.

### phase-8/release-talk — done (36fcf60, 83fe57b)
- What exists: `.github/workflows/pages.yml` (the playground at every push to main, once Pages is on), docs/RELEASE.md.
- Next step will use: https://muskec06.github.io/plantgate/, out since 2026-12-29; it was tried there with the playground test (Chromium).
- Run: `bash scripts/playground.sh`
- Decision: D-095.
- Open: "No artifacts named github-pages" in the workflow: start it again, it passes.

### phase-6/10-power-range — done (ce8be74)
- What exists: R1013 in `review.rs` (`power`, `fed`), tests/golden/review/power.plant, the interim report.
- Next step will use: nothing of it; `fed` is the way to do the same for flow, if it is wanted.
- Run: `stationowl review evals/change-solar-plant/good`
- Decision: D-094.
- Open: the last sentence of the brief of `change-solar-plant` and one line of the card are newer than the recorded runs.

## Tried and rejected
(none yet)
