# Before a release 0.1

What is ready, what is known to be missing, and what only the owner can decide.

## Ready
- Language, checks, lists, simulator, screens, requirements, plan and apply, revisions, history,
  alarms, users, web UI in English and Turkish, tools for agents.
- `scripts/package.sh` (archive with a service), `scripts/image.sh` (container), `scripts/site.py`
  (documents and playground): built and tried in CI, published nowhere.
- Backup and restore; a version for data folders with a kept folder that later versions must read.

## Known to be missing
- **No real device was ever read.** Everything ran against the built-in simulator, and the Modbus
  code against one other implementation (pymodbus). First thing to do with hardware: `plantgate read <plant>` against one device whose values are known.
- The web UI is tested in Chromium, Firefox and WebKit on Linux; never in Safari on a Mac or a telephone.
- x86_64 Linux only for package and image.
- Commands (phase 7) go to the simulator only, by a program of their own, `plantgate-command`, that
  is not in the package; `plantgate` itself has no code that builds a writing frame.
- Agents were measured with two models of one maker and nine small tasks only (README "For agents").
- One protocol (Modbus TCP); a serial line needs a gateway.
- No person but its makers has read the guide; an agent without knowledge of the repository has
  (phase-8/05c), and what it stumbled over is corrected.

## The owner decides
| Question | What depends on it |
| --- | --- |
| Does `plantgate-command` belong into the package? | commands go to the simulator only, so it is left out now |
| Who may use it, for what, and does it cost something? | LICENSE grants nothing to anybody now; a published package that nobody may run makes no sense |
| Is the repository to be private (D-004)? | CI minutes; links in the documents |
| Where do package, image, pages and playground go? | accounts, a domain, who can see them |
| Are releases signed, and who keeps the key? | now there is a SHA-256 beside the archive, which shows a damaged download but not a forged one |
| Is the name free? | nobody has looked for trade marks |

## On the day
1. `bash scripts/check.sh`, browser tests, `scripts/load-test.py` with and without `--changes 20`,
   and `--seconds 1500`.
2. The version in `Cargo.toml`; the notes below under that version.
3. `bash scripts/package.sh && bash scripts/image.sh && python3 scripts/site.py`.
4. Keep the data folder of this version in `crates/plantgate-cli/tests/kept` if its format is new.
5. Publish what was decided, and try the published files on an empty machine.

## Notes for 0.1 (draft)
First version. plantgate watches a plant that is written as a short text: it derives screens, lists,
alarms and tests from it, reads devices over Modbus TCP, keeps history and changes a running plant
without a gap. It only reads. It is not a safety system and is certified for nothing.
