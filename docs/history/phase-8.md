# phase-8 — history

## Handoff notes

### 01-backup — done (cfaeb7a)
- What exists: `crates/plantgate-backup` (`pack`, `look`, `unpack`), `plantgate backup|restore`,
  a test that saves a running plant and goes on elsewhere with an unbroken chain.
- Next step will use: `cargo build --release`, `serve`; the archive should have `restore` in its guide.
- Run: `plantgate backup data saved.tar --plant <plant> && plantgate restore saved.tar elsewhere`
- Decision: D-063.
- Open: files over 8 GB (one day of history) are refused; nothing is compressed or encrypted.

### 02-package — done (e83d68d)
- What exists: `scripts/package.sh` (static musl program, notices, service, install scripts),
  `scripts/package-test.sh`, `scripts/notices.py` (stops at a licence that is not allowed), CI job.
- Next step will use: `target/package/*.tar.gz`, `packaging/`.
- Run: `bash scripts/package.sh`
- Decision: D-064.
- Open: x86_64 only; not published; who may use it is still "nobody" by LICENSE.

### 03-docker — done (400f6f9)
- What exists: `packaging/Dockerfile` (`FROM scratch`, no root), `scripts/image.sh`, in the CI job.
- Next step will use: nothing of it.
- Run: `bash scripts/package.sh && bash scripts/image.sh` (needs Docker)
- Decision: D-065.
- Open: works on Linux only, because it shares the network of the host; not in any registry.

### 04-docs-site — done (ff73540)
- What exists: `docs/guide` (seven pages), `scripts/guide-test.py` (runs 30 commands and compares),
  `scripts/site.py` → `target/site`, all in check.sh.
- Next step will use: data folder as in `crates/plantgate-backup/src/lib.rs` (`is_ours`).
- Run: `python3 scripts/guide-test.py --update && python3 scripts/site.py`
- Decision: D-066.
- Open: the pages are English only; publishing waits for the user.

### 05-upgrade — done (3a2684b)
- What exists: `plantgate_revisions::format` (`known`, `mark`), asked for in main.rs before every
  command with a data folder; `tests/kept/data-1` and `kept.rs`.
- Next step will use: STATUS "Waits for the user", LICENSE, `results/`.
- Run: `cargo test -p plantgate-cli --test kept`
- Decision: D-067.
- Open: there is one version only, so no change from one to the next was ever made.

## Steps

| Step | Status | Commit |
| --- | --- | --- |
| [01-backup](../steps/phase-8/01-backup.md) | done | cfaeb7a |
| [02-package](../steps/phase-8/02-package.md) | done | e83d68d |
| [03-docker](../steps/phase-8/03-docker.md) | done | 400f6f9 |
| [04-docs-site](../steps/phase-8/04-docs-site.md) | done | ff73540 |
| [05-upgrade](../steps/phase-8/05-upgrade.md) | done | 3a2684b |
| [05b-other-modbus](../steps/phase-8/05b-other-modbus.md) | done | eb196a7 |
| [05c-newcomer](../steps/phase-8/05c-newcomer.md) | done | 3aafad0 |
| [06-release](../steps/phase-8/06-release.md) | done | 992963d |
| [07-line-noise](../steps/phase-8/07-line-noise.md) | done | 6bc0a75 |
| [08-short-stories](../steps/phase-8/08-short-stories.md) | done | bb39123 |
| [09-one-clock](../steps/phase-8/09-one-clock.md) | done | 2b4f7c5 |

### 05b-other-modbus — done (eb196a7)
- What exists: `scripts/modbus-test.py` (18 values of every type and area from a pymodbus server, its
  client against our devices, writes refused), in CI; no mistake was found. Also
  `plantgate-playground/tests/damaged.rs`: 300 damaged texts in every check, 24,000 tried once.
- Next step will use: `docs/RELEASE.md`, `scripts/load-test.py --seconds 1500` (soak-test.json).
- Run: `DAMAGED=12000 cargo test -p plantgate-playground --test damaged`
- Decision: D-068.

### 05c-newcomer — done (3aafad0)
- What exists: R1011 (`lang/review.rs`, `simulated`), P2006 (`sim::Report::trips`, `verify.rs`), the
  documents where a newcomer stumbled, `BROWSER=firefox|webkit` for `scripts/browser-test.js`; found
  on the way: Escape did not always close a faceplate, the address was written at every mouse move.
- Next step will use: docs/RELEASE.md, results/soak-test.json.
- Run: `cargo build -q && node scripts/browser-test.js`
- Decision: D-069.

### 06-release — done (992963d)
- What exists: `docs/RELEASE.md` (ready, missing, what the owner decides, what to do on the day, draft
  notes), README numbers with 25 minutes of load, the phase-end report; tests in three browsers.
- Next step will use: the answers in `docs/steps/phase-7/00-questions.md`, then `phase-7/01`.
- Run: `BROWSER=webkit node scripts/browser-test.js` (where that browser is installed)
- Decision: the version stays 0.0.1 until the owner says so; nothing is published.

### phase-8/release-talk — done (36fcf60, 83fe57b)
- What exists: `.github/workflows/pages.yml` (the playground at every push to main, once Pages is on), docs/RELEASE.md.
- Next step will use: https://muskec06.github.io/plantgate/, out since 2026-12-29; it was tried there with the playground test (Chromium).
- Run: `bash scripts/playground.sh`
- Decision: D-095.
- Open: "No artifacts named github-pages" in the workflow: start it again, it passes.

### phase-8/new-name — done (3df05bf)
- What exists: everything is called `stationowl`; `BEFORE` in `format.rs` and `record.rs` and `read` in stationowl-revisions still know data folders written under `plantgate`.
- Next step will use: `stationowl-<area>` crates, binary `stationowl`, `STATIONOWL_PASSWORD`.
- Run: `cargo run -q -p stationowl-cli -- --help`
- Decision: D-096. History, reports, step files and older decisions keep the old name.
- Open: nothing; the repository keeps the name `plantgate` for now (D-097), so addresses with `muskec06` are right.

### phase-8/07-line-noise — done (6bc0a75)
- What exists: `crates/stationowl-modbus/tests/noise/mod.rs` (`Noise`, `each`), `src/noisy.rs` (headers, requests, answers, a client against bad devices), `crates/stationowl-sim/tests/noise.rs`.
- Next step will use: `each(what, count, make, hold)` prints the seed and the bytes; nothing of it is needed for 08.
- Run: `NOISE_SEED=5 NOISE_TIMES=10 cargo test -p stationowl-modbus --lib noisy -- --nocapture`
- check.sh: 150,300 cases in 1.3 s and 120 connections with up to 12 frames in 2.4 s; once 6,012,000 and 2,250. No mistake was found in the code; 8 of 8 mistakes made on purpose were.
- Open: an adapter that opens a serial line would need the same.

### phase-8/08-short-stories — done (bb39123)
- What exists: `crates/stationowl-runtime/tests/told/mod.rs` (`every`, `tell`), `src/alarms/stories.rs` (11 events), `crates/stationowl-command/src/desk/stories.rs` (13 events, three kinds of device).
- Next step will use: nothing of it; both machines take the time as an argument already, only their tests read the clock.
- Run: `STORY_LONGER=1 cargo test -p stationowl-runtime --lib every_short -- --nocapture`
- N: 6 for the alarm (1,771,561 stories, 0.7 s), 5 for the desk (3 × 371,293, 1.2 s); CI one longer. No rule was broken; 12 of 12 mistakes made on purpose were found, by the older tests too.
- Decision: a shelved alarm is still recorded, as before (D-014); the draft of the step had it otherwise.

### phase-8/09-one-clock — done (2b4f7c5)
- What exists: `clippy.toml` (`disallowed-methods`), `expect(clippy::disallowed_methods, reason = …)` where the clock may be read.
- 16 places in the product: cli `main` (`with_plant`), `mcp`, `serve`; command `main` (`send`, `may`), `serve`, `wire`; modbus `client`, `server`; revisions `door`; runtime `collector`, `history`, `lib` (`now`); web `http`, `lib` (`stream`), `session`. 14 in tests.
- Next step will use: the time as an argument; a new adapter gets an `expect` with its reason.
- Run: `cargo clippy --workspace --all-targets -- -D warnings`
- Decision: D-098. Tried on purpose in core, layout, svg, sim, `alarms.rs` and `desk.rs`: refused in all six.
