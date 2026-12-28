# Phase 6 / 04a — A runner for the tasks

**Goal:** Everything for recorded runs is ready and tested before anybody spends money.

**To do**
- `scripts/agent-run.py`: a model, the card, the tools of `plantgate mcp`, four tools for the files
  of one folder, and a task; tokens and cost as the service counts them, calls of tools, the talk.
- A budget over all runs that is asked before each request; no request to a service that is not on
  this computer without one.
- Runs that failed are kept and counted; those that the service or the budget cut short are told apart.
- `--self-test` against a made-up service: one that does it right, a lazy one, one that never ends,
  a busy, a closed and a dear one.

**Done when:** check.sh is clean and has the self-test in it; push.

**Out of scope:** Any request to a real service (04b).
