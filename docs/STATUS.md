# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-8/05-upgrade
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-6-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4, 5, 6

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | done |
| 4 | Web UI | done |
| 5 | Requirements, rules, safe change | done |
| 6 | Agent tooling | done, but for 04b |
| 7 | Commands | waits for the user |
| 8 | Release 0.1 | active |

## Waits for the user

| Step | Question |
| --- | --- |
| [phase-6/04b-runs](steps/phase-6/04b-runs.md) | which models, which account, the most it may cost |
| [phase-7/00-questions](steps/phase-7/00-questions.md) | the scope of commands; the steps after it are planned |

## Phase 8 — Release 0.1

| Step | Status | Commit |
| --- | --- | --- |
| [01-backup](steps/phase-8/01-backup.md) | done | cfaeb7a |
| [02-package](steps/phase-8/02-package.md) | done | e83d68d |
| [03-docker](steps/phase-8/03-docker.md) | done | 400f6f9 |
| [04-docs-site](steps/phase-8/04-docs-site.md) | done | ff73540 |
| [05-upgrade](steps/phase-8/05-upgrade.md) | pending | |
| [06-release](steps/phase-8/06-release.md) | pending | |

## Latest handoff notes

### 04-docs-site — done (ff73540)
- What exists: `docs/guide` (seven pages), `scripts/guide-test.py` (runs 30 commands and compares),
  `scripts/site.py` → `target/site`, all in check.sh.
- Next step will use: data folder as in `crates/plantgate-backup/src/lib.rs` (`is_ours`).
- Run: `python3 scripts/guide-test.py --update && python3 scripts/site.py`
- Decision: D-066.
- Open: the pages are English only; publishing waits for the user.

### 03-docker — done (400f6f9)
- What exists: `packaging/Dockerfile` (`FROM scratch`, no root), `scripts/image.sh`, in the CI job.
- Next step will use: nothing of it.
- Run: `bash scripts/package.sh && bash scripts/image.sh` (needs Docker)
- Decision: D-065.
- Open: works on Linux only, because it shares the network of the host; not in any registry.

### 02-package — done (e83d68d)
- What exists: `scripts/package.sh` (static musl program, notices, service, install scripts),
  `scripts/package-test.sh`, `scripts/notices.py` (stops at a licence that is not allowed), CI job.
- Next step will use: `target/package/*.tar.gz`, `packaging/`.
- Run: `bash scripts/package.sh`
- Decision: D-064.
- Open: x86_64 only; not published; who may use it is still "nobody" by LICENSE.

## Tried and rejected
(none yet)
