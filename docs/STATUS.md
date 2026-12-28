# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-5/01-rules
**Report counter:** 0 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-4-phase-end.md
**Completed phases:** 0, 1, 2, 3, 4

## Phases

| Phase | Name | Status |
| --- | --- | --- |
| 0 | Foundation (model core, language v0, resolver and check, examples) | done |
| 1 | Simulator | done |
| 2 | Layout and process screen | done |
| 3 | Runtime | done |
| 4 | Web UI | done |
| 5 | Requirements, rules, safe change | active |
| 6 | Agent tooling | planned |
| 7 | Commands | planned |
| 8 | Release 0.1 | planned |

## Phase 5 — Requirements, rules, safe change

| Step | Status | Commit |
| --- | --- | --- |
| [00-network](steps/phase-5/00-network.md) | pending: needs the user's answer | |
| [01-rules](steps/phase-5/01-rules.md) | pending | |
| [02-requirements](steps/phase-5/02-requirements.md) | pending | |
| [03-plan](steps/phase-5/03-plan.md) | pending | |
| [04-apply](steps/phase-5/04-apply.md) | pending | |
| [05-revisions](steps/phase-5/05-revisions.md) | pending | |
| [06-phase-6-plan](steps/phase-5/06-phase-6-plan.md) | pending | |

## Latest handoff notes

### 07-phase-5-plan — done (1a544b6)
- What exists: docs/steps/phase-5/00–06, docs/reports/2026-12-28-phase-4-phase-end.md.
- Next step will use: `lang::{compile,Origins,Diagnostic}`, `lang/codes.rs`, `layout::quality`.
- Run: `bash scripts/check.sh`
- Decision: 06b moved to phase-5/00 and waits for the user; the hash for unknown names is made
  only when somebody signs in (it had doubled the memory at the start).
- Open: the answer to phase-5/00; start with 01 without it.

### 06a-sign-in — done (8f63c06)
- What exists: crate `plantgate-users` (`Users::{sign_in,who,sign_out,required}`, `add`, `remove`),
  `plantgate user`, `/api/session[/end]`, `session.rs` (`Who`), `session.ts`, journal of the door.
- Next step will use: `is_local` and `fields` in `plantgate-web/src/lib.rs`, `session::cookie_name`.
- Run: `cargo test -q -p plantgate-users -p plantgate-web`
- Decision: D-047, D-048; without `users.txt` the server is open to this computer, as before.
- Open: 06b waits for the user's answer; until then go on with 07. The licence texts of the
  external crates must come with a binary that is given to others (phase of the first release).

### 05-languages — done (5c1b2cf)
- What exists: `Plant::{texts,translate,labels,in_language}`, `Live::in_language`, `Told` per
  language in `plantgate-web`, `lang=CODE` on every address, `--lang` for tags, alarms, render.
- `scripts/texts.py` (in check.sh): no unused key, no text for people outside `text.ts`.
- Next step will use: `post()` in `plantgate-web/src/lib.rs` (`by`), `settings.userName`.
- Run: `cargo run -q -p plantgate-cli -- render examples/hydraulic-unit --lang tr --quality`
- Decision: D-046; a language without texts falls back to the texts as written.
- Open: only hydraulic-unit has Turkish texts; 4/06 needs the user's answer about the network.

## Tried and rejected
(none yet)
