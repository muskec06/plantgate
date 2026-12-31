# Phase 6 — Agent tooling — history

## Steps

| Step | Status | Commit |
| --- | --- | --- |
| [01-mcp](../steps/phase-6/01-mcp.md) | done | e1e4660 |
| [02-language-card](../steps/phase-6/02-language-card.md) | done | 67c00d1 |
| [03-tasks](../steps/phase-6/03-tasks.md) | done | f3aa25b |
| [04a-runner](../steps/phase-6/04a-runner.md) | done | cb0f974 |
| [04b-runs](../steps/phase-6/04b-runs.md) | done | fa8efb0 |
| [05-benchmark](../steps/phase-6/05-benchmark.md) | done | c5e16a1 |
| [06-playground](../steps/phase-6/06-playground.md) | done | 3bcefa8 |
| [07-phase-7-plan](../steps/phase-6/07-phase-7-plan.md) | done | fecb325 |
| [08-hard-tasks](../steps/phase-6/08-hard-tasks.md) | done | ad3aebb |
| [09-differences](../steps/phase-6/09-differences.md) | done | ed464f1 |
| [10-power-range](../steps/phase-6/10-power-range.md) | done | ce8be74 |

## Handoff notes

### 01-mcp — done (e1e4660)
- What exists: `plantgate mcp <folder> [--server]`, crate `plantgate-mcp` (`Server::serve`, `Tool`,
  `Json`), `plantgate-cli/src/mcp.rs` (`TOOLS`, `RUNNING`, `Reach::place`), tests/mcp.rs.
- Next step will use: `TOOLS` (one more: `card`), docs/LANGUAGE.md, the words in `plantgate-core/src/lang`.
- Run: `plantgate mcp examples` as the command of a client.
- Decision: D-056, D-057. Tried once by hand with the official JavaScript clients 1.32.3 and 2.6.0
  over all three revisions; they are not part of the tests. The list of tools has 4.4 kB.

### 02-language-card — done (67c00d1)
- What exists: docs/CARD.md, `plantgate card`, the tool `card`, `plantgate-cli/tests/card.rs`.
- Next step will use: `plantgate verify --csv`, `review`, `tags --csv`, `alarms --csv`, `card`.
- Run: `cargo run -q -p plantgate-cli -- card`
- Decision: D-058. Tokens are not told: they differ between models; the README has words and bytes.
- Open: whether an agent writes a correct plant with it is measured in step 04.

### 03-tasks — done (f3aa25b)
- What exists: `evals/` (nine tasks: brief.md, exam.json, exam.req), `scripts/evals.py`
  (`examine`, `--start`, `--self-test` in check.sh); 39 answers are examined in 4 s.
- Next step will use: `evals.examine(task, folder)`, `plantgate mcp`, `plantgate card`.
- Run: `python3 scripts/evals.py --start add-pump /tmp/x && python3 scripts/evals.py add-pump /tmp/x`
- Decision: D-059.
- Open: no agent has tried the briefs yet, so one may still leave out something that is examined.

### 04a-runner — done (cb0f974)
- What exists: `scripts/agent-run.py` (`one_run`, `Purse`, `Hands`, `--self-test` in check.sh).
- Next step will use: `plantgate {tags,alarms} --csv`, `render`, `readme-numbers.py`.
- Run: `python3 scripts/agent-run.py --self-test`
- Decision: D-060. Step 04 is split; 04b waits for the user: which models, which account, how much.
- Open: no real service was asked; the format was read in the documents of OpenRouter only.

### 05-benchmark — done (c5e16a1)
- What exists: `scripts/size.py` → `results/size.json` (checked by check.sh), a table in the README.
- Next step will use: `plantgate_core::lang::compile`, `plantgate_layout::screens`,
  `plantgate_svg::svg`, `plantgate_sim::Simulation`.
- Run: `python3 scripts/size.py`
- Decision: the smaller number (equal units once) comes first; no other product is named.

### 06-playground — done (3bcefa8)
- What exists: `crates/plantgate-playground` (`Bench`), `playground/`, `scripts/playground.sh`
  → `target/playground` (862 kB, 313 kB compressed), a browser test for it, both in CI.
- Next step will use: docs/PROJECT.md §5 phase 7, D-010.
- Run: `bash scripts/playground.sh && python3 -m http.server -d target/playground`
- Decision: D-061.
- Open: publishing waits for the user; the screens are in the language the plant is written in.

### 07-phase-7-plan — done (fecb325)
- What exists: docs/steps/phase-7 (questions and six steps), docs/steps/phase-8 (six steps).
- Next step will use: `plantgate_runtime` history and `plantgate-revisions` folders, `plantgate-users`.
- Run: `bash scripts/check.sh`
- Decision: D-062: phase 7 waits for the user, phase 8 goes first.
- Open: phase-6/04b, phase-7/00 and publishing the playground wait for the user.

### phase-6/04b-runs — done (fa8efb0)
- What exists: `scripts/agent-import.py` (transcripts of Claude Code), `evals/RULES.md`, `results/evals.json`, README table.
- Next step will use: nothing of it; `agent-run.py` stays for services that cost money and was never tried with one.
- Run: `python3 scripts/agent-import.py <runs> <transcripts>`
- Decision: D-091. The brief of build-hydraulic-unit now names the commands; its two earlier runs were made again.
- Open: 53 of 53 pass, so the tasks are too easy to compare models; other makers and small models are not measured;
  the agents saw CLAUDE.md of this repository.

### phase-6/08-hard-tasks — done (ad3aebb)
- What exists: five tasks in `evals/`; `scripts/evals.py` also compares a log, prices, words, texts and one file only.
- Next step will use: `python3 scripts/evals.py --start <task> <folder>`, then `agent-import.py <runs> <transcripts>`.
- Run: `python3 scripts/evals.py --self-test`
- Decision: D-092. 30 of 30 pass, so these do not tell the two models apart either.
- Open: what the runs found missing in templates went into 09.

### phase-6/09-differences — done (ed464f1)
- What exists: `use … device "…"` and any statement of a unit below `use` (`resolve.rs`: `Item::device`, `one_device`), P1024.
- Next step will use: nothing of it; docs/LANGUAGE.md "Templates" and docs/CARD.md say it.
- Run: `cargo test -q -p stationowl-core --test golden`
- Decision: D-093. The two tasks were done again, 12 runs, 11 counted, all right: the plants have 411 to 500 words
  instead of 607 to 802, with 37 to 64 % of the tokens written (seconds do not compare: other load).
- Open: nothing can be taken away from a template.

### phase-6/10-power-range — done (ce8be74)
- What exists: R1013 in `review.rs` (`power`, `fed`), tests/golden/review/power.plant, the interim report.
- Next step will use: nothing of it; `fed` is the way to do the same for flow, if it is wanted.
- Run: `stationowl review evals/change-solar-plant/good`
- Decision: D-094.
- Open: the last sentence of the brief of `change-solar-plant` and one line of the card are newer than the recorded runs.
