# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-8/03-docker
**Report counter:** 2 completed steps (interim report at 4; phase report at phase end)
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
| [03-docker](steps/phase-8/03-docker.md) | pending | |
| [04-docs-site](steps/phase-8/04-docs-site.md) | pending | |
| [05-upgrade](steps/phase-8/05-upgrade.md) | pending | |
| [06-release](steps/phase-8/06-release.md) | pending | |

## Latest handoff notes

### 02-package — done (e83d68d)
- What exists: `scripts/package.sh` (static musl program, notices, service, install scripts),
  `scripts/package-test.sh`, `scripts/notices.py` (stops at a licence that is not allowed), CI job.
- Next step will use: `target/package/*.tar.gz`, `packaging/`.
- Run: `bash scripts/package.sh`
- Decision: D-064.
- Open: x86_64 only; not published; who may use it is still "nobody" by LICENSE.

### 01-backup — done (cfaeb7a)
- What exists: `crates/plantgate-backup` (`pack`, `look`, `unpack`), `plantgate backup|restore`,
  a test that saves a running plant and goes on elsewhere with an unbroken chain.
- Next step will use: `cargo build --release`, `serve`; the archive should have `restore` in its guide.
- Run: `plantgate backup data saved.tar --plant <plant> && plantgate restore saved.tar elsewhere`
- Decision: D-063.
- Open: files over 8 GB (one day of history) are refused; nothing is compressed or encrypted.

### 07-phase-7-plan — done (fecb325)
- What exists: docs/steps/phase-7 (questions and six steps), docs/steps/phase-8 (six steps).
- Next step will use: `plantgate_runtime` history and `plantgate-revisions` folders, `plantgate-users`.
- Run: `bash scripts/check.sh`
- Decision: D-062: phase 7 waits for the user, phase 8 goes first.
- Open: phase-6/04b, phase-7/00 and publishing the playground wait for the user.

## Tried and rejected
(none yet)
