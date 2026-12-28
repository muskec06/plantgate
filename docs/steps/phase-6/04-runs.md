# Phase 6 / 04 — Recorded runs

**Goal:** Numbers instead of claims: how often agents get it right and what it costs.

**To do**
- **Ask the user first:** which models, through which account, and the most it may cost.
- `scripts/agent-run.py`: a model, the card, the MCP tools and a task; it keeps the transcript, the
  tokens as the service counts them and the calls of tools; several runs for each task.
- `results/evals.json` with date and names of the models; README numbers from it by script.
- Runs that failed are kept and counted like all others.

**Done when:** check.sh is clean; results are recorded for every task, or the step waits for the user's answer; push.

**Out of scope:** Choosing a model for the user.
