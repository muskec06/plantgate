# Phase 7 — Commands — history

## Steps

| Step | Status | Commit |
| --- | --- | --- |
| [00-questions](../steps/phase-7/00-questions.md) | done | 738f8a1 |
| [01-model](../steps/phase-7/01-model.md) | done | 7827cfb |
| [02-commander](../steps/phase-7/02-commander.md) | done | a20572b |
| [03-select-confirm](../steps/phase-7/03-select-confirm.md) | done | f0973b3 |
| [04-audit](../steps/phase-7/04-audit.md) | done | 8c600d8 |
| [04b-look](../steps/phase-7/04b-look.md) | done | ac45238 |
| [04c-motion](../steps/phase-7/04c-motion.md) | done | cf199b7 |
| [04d-cards](../steps/phase-7/04d-cards.md) | done | 52c9d0c |
| [05-page](../steps/phase-7/05-page.md) | done | 82b4035 |
| [06-phase-end](../steps/phase-7/06-phase-end.md) | done | this push |

## Handoff notes

### 00-questions — done (738f8a1)
- What exists: the owner's answers as D-070 to D-073, and the steps 01 and 02 changed after them.
- Next step will use: `crates/plantgate-core/src/lang` (`parser.rs`, `resolve.rs`, `check.rs`),
  `docs/LANGUAGE.md`, `docs/CARD.md`.
- Run: `plantgate explain P1011` (an address used twice, the pattern for commands)
- Decision: D-070, D-071, D-072, D-073.
- Open: `plantgate-runtime --test change` failed once in check.sh; 366 runs, also under load, did not
  show it again. When it fails, keep the message: the exact times in it are the suspects.

### 01-model — done (7827cfb)
- What exists: `model/command.rs` (`Order`, `Command`, `Condition`, `Plant::effect_of`, `conditions_of`),
  `command` blocks and `condition … needs …`, P0017, P1021 to P1023, R1012, `plantgate commands`,
  the MCP tool of that name; hydraulic-unit has 8 commands. Nothing sends them.
- Next step will use: `Command { station, address, value, … }`, `crates/plantgate-modbus/src`
  (`Image`, `Server`: functions 1 to 4), `Simulation::act`, D-028, D-071, D-072.
- Run: `plantgate commands examples/hydraulic-unit`
- Decision: D-074, D-075.
- Open: after a hand command no order gives a pump back to its automatic control (step 02).

### 02-commander — done (a20572b)
- What exists: `crates/plantgate-command` (no library): `wire::send` (functions 5 and 6, this computer
  only, asks for the simulator first), `permit` (`commanders.txt`), `allow|deny|list|send`; in
  `plantgate-sim` `Orders` and `Simulation::order`, `take_over`; `Server::start_with` for other functions.
- Next step will use: `main.rs` (`send` refuses a command with conditions), `Plant::effect_of`,
  `conditions_of`; a value must be read without `plantgate-modbus` writing (its `Client` only reads).
- Run: `serve … --simulate --port-base 5020`, then `plantgate-command send …` (docs/LANGUAGE.md)
- Decision: D-076 to D-079.
- Open: wrong passwords are counted per process, so `send` does not slow a guesser down (step 03 or 05).

### 03-select-confirm — done (f0973b3)
- What exists: `plantgate-command/src/desk.rs` (`Desk::select`, `confirm`, `result`; `Held`, `Outcome`,
  trait `Field`), `send` as select, type again, look; `Condition::holds`, `Limit::holds`; report
  `docs/reports/2026-12-29-phase-7-interim.md`.
- Next step will use: `Held` and `Outcome` as what the journal says; `plantgate-runtime/src/history`
  for the chain of hashes; `crates/plantgate-core/src/lang/requirement.rs` for `verify`.
- Run: `plantgate-command send HPU/P1 stop --data … --user … --device …` (docs/LANGUAGE.md)
- Decision: D-080 to D-082.

### 04-audit — done (8c600d8)
- What exists: `plantgate-revisions/src/commands.rs` (`Entry`, `add`, `read` → `Journal`), `Journal` in
  `plantgate-command/src/main.rs`, `plantgate history <data> --commands` and `--check`; in `.req`
  `condition HPU/P1 start needs HPU/LT1 > 10 %` (`What::Condition`, `held`).
- Next step will use: `Desk` for several sessions, `commands::read`, `permit::who`; the page has the
  user's session in `plantgate-users`, the commander a process of its own.
- Run: `plantgate history <data> --commands`
- Decision: D-083, D-084.

### 04b-look — done (ac45238)
- What exists: new colours in `plantgate-svg/src/{light,dark,style}.css`, `web/style.css`, `playground/style.css`;
  `sign(priority, x, y)` in `plantgate-svg/src/lib.rs`, `Live::alarms` (worst priority per equipment, class
  `in-high` on its group), `web/src/mark.ts` (`mark(priority, on)`), `drawPlace` in `main.ts`.
- Next step will use: `Live::status` and `data-from`/`data-to` of a pipe for the flow; the stream sends only
  `g[data-id]` (`parts`), so pipes need an id of their own there.
- Run: `node scripts/browser-test.js <folder>` (pictures)
- Decision: D-085, D-086.

### 04c-motion — done (cf199b7)
- What exists: `plantgate-svg/src/flow.rs` (`flows`, `Flow::is_in`), `motion.css`, `Live::flows`, `Shown::new`,
  `Live::mark_equipment` (a shelved or delayed alarm marked the equipment since 04b: mended); groups
  `g.flow` in `parts`; page `patch.ts` (keeps elements), `applyMotion` in `settings.ts`.
- Next step will use: `Plant::alarms` for the normal range, `limitsOf` and `gauge` in `faceplate.ts`, `Chart`.
- Run: `node scripts/browser-test.js <folder>` (picture `motion`)
- Decision: D-087. Measured: the browser's main thread 4.4 % with 10 movements (0.7 % without), PV screen
  with 35 inverters 2.8 %; server with 5,000 tags 1.1 % of a core (0.9 % before).
- Open: Safari jumps to a new level where it cannot glide.

### 04d-cards — done (52c9d0c)
- What exists: `plantgate-layout/src/cards.rs` (`cards(plant, scene)`), `plantgate-svg/src/peers.rs` (bars and
  `odd`), `/api/plant` with `cards`, `side`, `history`, `/api/values?of=ID,ID`; page `cards.ts`, `normal` and
  `turnNeedle` in `faceplate.ts`; `scripts/page-picture.js` (README picture); report interim-2.
- Next step will use: `Desk` for several sessions, `commands::read`, `permit::who`; `faceplate.ts` for the
  buttons; the place of the cards is taken by an open faceplate (`rest`).
- Run: `node scripts/browser-test.js <folder>` (pictures `cards`, `field`, `cards-telephone`)
- Decision: D-088.
- Open: card and drawing can differ for up to a second.

### 05-page — done (82b4035)
- What exists: `plantgate-command/src/serve.rs` (`serve`, for the page), `plantgate-revisions/src/door.rs` (`ask`,
  `proof`, `simulate`), `plantgate-web/src/command.rs` (carries only), `/api/command`, `/api/commands`; page
  `command.ts` (faceplate), `commandlog.ts` (#/commands), the line "Simulated plant" in every view.
- Next step will use: nothing of it; 06 closes the phase (report, history, STATUS).
- Run: `plantgate serve P --data D --simulate`, `plantgate-command allow D NAME`, `plantgate-command serve P --data D`
- Decision: D-089, D-090.
- Open: an open faceplate keeps the permission alive for up to 13 hours; only `--simulate` shows the line, not
  devices given with `--device`; only hydraulic-unit has commands, the other two got them in the browser test.

### 06-phase-end — done (this push)
- What exists: the report of the phase; the table and older notes in docs/history/phase-7.md.
- Next step will use: whatever the user chooses; a new phase begins with its step files from docs/PROJECT.md §5.
- Run: `python3 scripts/progress.py`
- Open: shorten how long an open faceplate keeps the permission to command before a real device is discussed.
