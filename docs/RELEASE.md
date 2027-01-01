# Before a release 0.1

What is ready, what is known to be missing, and what only the owner can decide.

## Ready
- Language, checks, lists, simulator, screens, requirements, plan and apply, revisions, history,
  alarms, users, web UI in English and Turkish, tools for agents.
- `scripts/package.sh` (archive with a service), `scripts/image.sh` (container), `scripts/site.py`
  (documents and playground): built and tried in CI; only the playground is put on a page, as a trial.
- Backup and restore; a version for data folders with a kept folder that later versions must read.

## Known to be missing
- **No real device was ever read.** Everything ran against the built-in simulator, and the Modbus
  code against one other implementation (pymodbus) and a simulated meter with the manners of real ones (`tests/device`). First thing to do with hardware: `stationowl read <plant>` against one device whose values are known.
- The web UI is tested in Chromium, Firefox and WebKit on Linux; never in Safari on a Mac or a telephone.
- x86_64 Linux only for package and image.
- Commands (phase 7) go to the simulator only, by a program of their own, `stationowl-command`, that
  is not in the package; `stationowl` itself has no code that builds a writing frame.
- Agents were measured with two models of one maker and fourteen tasks only (README "For agents").
- Two protocols: Modbus TCP (a serial line needs a gateway) and MQTT 3.1.1 (with TLS 1.2 or 1.3), tried against one other
  implementation each (pymodbus, amqtt).
- No person but its makers has read the guide; an agent without knowledge of the repository has
  (phase-8/05c), and what it stumbled over is corrected.

## The owner decided (2026-12-29, D-095)
- Nobody gets 0.1 for now; LICENSE stays as it is, and so signing and prices wait.
- The repository stays public for now and becomes private at a later stage. Then a push that runs CI on two
  branches costs about 20 minutes of the account; run it on one.
- The playground is tried as a page of this repository (`.github/workflows/pages.yml`). Whoever has the
  address can open it; search engines are asked not to list it. It is switched on and off under
  Settings, Pages. When the repository becomes private, look at it again: the page may go away or stay public.
- The product is called `stationowl` (D-096); the repository keeps its name `plantgate` for now (D-097), and
  with it the address of the playground. If it gets another one: Cargo.toml, LICENSE, README.md and
  docs/CONTINUE.md hold the address, and the page moves without a redirect.

## The owner decides
| Question | What depends on it |
| --- | --- |
| Is the new name free as a trade mark? | It is `stationowl` since D-096, because a company in Italy sells a service under the old one, `plantgate`, that watches heating and cooling plants. On 2026-12-29 nobody was found on the web, on GitHub or in the package lists, and .com and .dev were not registered. A search on the web is no search in the registers: ask a trade mark attorney (EU and Turkey, classes 9 and 42) before anything is given to anybody |
| Does `stationowl-command` belong into the package? | commands go to the simulator only, so it is left out now |

## On the day
1. `bash scripts/check.sh`, browser tests, `scripts/load-test.py` with and without `--changes 20`,
   and `--seconds 1500`.
2. The version in `Cargo.toml`; the notes below under that version.
3. `bash scripts/package.sh && bash scripts/image.sh && python3 scripts/site.py`.
4. Keep the data folder of this version in `crates/stationowl-cli/tests/kept` if its format is new.
5. Publish what was decided, and try the published files on an empty machine.

## Notes for 0.1 (draft)
First version. stationowl watches a plant that is written as a short text: it derives screens, lists,
alarms and tests from it, reads devices over Modbus TCP and MQTT, keeps history and changes a running plant
without a gap. It only reads. It is not a safety system and is certified for nothing.
