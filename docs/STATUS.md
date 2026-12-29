# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-7/04b-look
**Report counter:** 1 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-29-phase-7-interim.md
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
| 7 | Commands | active, simulator only |
| 8 | Release 0.1 | ready; publishing waits for the user |

## Waits for the user

| Step | Question |
| --- | --- |
| [phase-6/04b-runs](steps/phase-6/04b-runs.md) | which models, which account, the most it may cost |
| [release](RELEASE.md) | the table "The owner decides": licence, private or not, where it is published, signing |

## Phase 7 — Commands

| Step | Status | Commit |
| --- | --- | --- |
| [00-questions](steps/phase-7/00-questions.md) | done | 738f8a1 |
| [01-model](steps/phase-7/01-model.md) | done | 7827cfb |
| [02-commander](steps/phase-7/02-commander.md) | done | a20572b |
| [03-select-confirm](steps/phase-7/03-select-confirm.md) | done | f0973b3 |
| [04-audit](steps/phase-7/04-audit.md) | done | 8c600d8 |
| [04b-look](steps/phase-7/04b-look.md) | pending | |
| [04c-motion](steps/phase-7/04c-motion.md) | pending | |
| [04d-cards](steps/phase-7/04d-cards.md) | pending | |
| [05-page](steps/phase-7/05-page.md) | pending | |
| [06-phase-end](steps/phase-7/06-phase-end.md) | pending | |

## Latest handoff notes

### 04-audit — done (8c600d8)
- What exists: `plantgate-revisions/src/commands.rs` (`Entry`, `add`, `read` → `Journal`), `Journal` in
  `plantgate-command/src/main.rs`, `plantgate history <data> --commands` and `--check`; in `.req`
  `condition HPU/P1 start needs HPU/LT1 > 10 %` (`What::Condition`, `held`).
- Next step will use: `Desk` for several sessions, `commands::read`, `permit::who`; the page has the
  user's session in `plantgate-users`, the commander a process of its own.
- Run: `plantgate history <data> --commands`
- Decision: D-083, D-084.

### 03-select-confirm — done (f0973b3)
- What exists: `plantgate-command/src/desk.rs` (`Desk::select`, `confirm`, `result`; `Held`, `Outcome`,
  trait `Field`), `send` as select, type again, look; `Condition::holds`, `Limit::holds`; report
  `docs/reports/2026-12-29-phase-7-interim.md`.
- Next step will use: `Held` and `Outcome` as what the journal says; `plantgate-runtime/src/history`
  for the chain of hashes; `crates/plantgate-core/src/lang/requirement.rs` for `verify`.
- Run: `plantgate-command send HPU/P1 stop --data … --user … --device …` (docs/LANGUAGE.md)
- Decision: D-080 to D-082.

### 02-commander — done (a20572b)
- What exists: `crates/plantgate-command` (no library): `wire::send` (functions 5 and 6, this computer
  only, asks for the simulator first), `permit` (`commanders.txt`), `allow|deny|list|send`; in
  `plantgate-sim` `Orders` and `Simulation::order`, `take_over`; `Server::start_with` for other functions.
- Next step will use: `main.rs` (`send` refuses a command with conditions), `Plant::effect_of`,
  `conditions_of`; a value must be read without `plantgate-modbus` writing (its `Client` only reads).
- Run: `serve … --simulate --port-base 5020`, then `plantgate-command send …` (docs/LANGUAGE.md)
- Decision: D-076 to D-079.
- Open: wrong passwords are counted per process, so `send` does not slow a guesser down (step 03 or 05).

## Tried and rejected
(none yet)
