# Phase 6 / 04b — Recorded runs

**Goal:** Numbers instead of claims: how often agents get it right and what it costs.

**Before it starts, the user decides:** which models, through which account, and the most it may cost.

**To do**
- One run of one small task first; read the talk and correct what is the fault of the runner or a brief.
- `python3 scripts/agent-run.py --url … --model … --budget …`: every task three times for each model.
- Read the failed talks: a brief that leaves out what is examined is corrected and all runs of that
  task are made again; nothing else is made again.
- A README table from results/evals.json by script, with date, names of the models, runs and failures.

**Done when:** check.sh is clean; every task is recorded for the models that the user chose; push.

**Out of scope:** Choosing a model for the user.
