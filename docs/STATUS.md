# Status

Each session runs the first "pending" or "partial" step in the table below.
Rules: CLAUDE.md → "Session routine".

**Next step:** phase-7/03-select-confirm
**Report counter:** 3 completed steps (interim report at 4; phase report at phase end)
**Last report:** docs/reports/2026-12-28-phase-8-phase-end.md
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
| [03-select-confirm](steps/phase-7/03-select-confirm.md) | pending | |
| [04-audit](steps/phase-7/04-audit.md) | pending | |
| [05-page](steps/phase-7/05-page.md) | pending | |
| [06-phase-end](steps/phase-7/06-phase-end.md) | pending | |

## Latest handoff notes

### 02-commander — done (a20572b)
- What exists: `crates/plantgate-command` (no library): `wire::send` (functions 5 and 6, this computer
  only, asks for the simulator first), `permit` (`commanders.txt`), `allow|deny|list|send`; in
  `plantgate-sim` `Orders` and `Simulation::order`, `take_over`; `Server::start_with` for other functions.
- Next step will use: `main.rs` (`send` refuses a command with conditions), `Plant::effect_of`,
  `conditions_of`; a value must be read without `plantgate-modbus` writing (its `Client` only reads).
- Run: `serve … --simulate --port-base 5020`, then `plantgate-command send …` (docs/LANGUAGE.md)
- Decision: D-076 to D-079.
- Open: wrong passwords are counted per process, so `send` does not slow a guesser down (step 03 or 05).

### 01-model — done (7827cfb)
- What exists: `model/command.rs` (`Order`, `Command`, `Condition`, `Plant::effect_of`, `conditions_of`),
  `command` blocks and `condition … needs …`, P0017, P1021 to P1023, R1012, `plantgate commands`,
  the MCP tool of that name; hydraulic-unit has 8 commands. Nothing sends them.
- Next step will use: `Command { station, address, value, … }`, `crates/plantgate-modbus/src`
  (`Image`, `Server`: functions 1 to 4), `Simulation::act`, D-028, D-071, D-072.
- Run: `plantgate commands examples/hydraulic-unit`
- Decision: D-074, D-075.
- Open: after a hand command no order gives a pump back to its automatic control (step 02).

### 00-questions — done (738f8a1)
- What exists: the owner's answers as D-070 to D-073, and the steps 01 and 02 changed after them.
- Next step will use: `crates/plantgate-core/src/lang` (`parser.rs`, `resolve.rs`, `check.rs`),
  `docs/LANGUAGE.md`, `docs/CARD.md`.
- Run: `plantgate explain P1011` (an address used twice, the pattern for commands)
- Decision: D-070, D-071, D-072, D-073.
- Open: `plantgate-runtime --test change` failed once in check.sh; 366 runs, also under load, did not
  show it again. When it fails, keep the message: the exact times in it are the suspects.

## Tried and rejected
(none yet)
