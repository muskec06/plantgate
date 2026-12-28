# Phase 6 / 03 — Tasks with an examiner

**Goal:** Whether an agent can do the work is decided by a program.

**To do**
- `evals/<task>/`: a brief as a customer would write it, the starting files, and an examiner made of
  requirements (`.req`), limits for findings of `review` and lists that must be there. Ids may be
  chosen freely where the brief does not name them.
- The three example plants from a brief, and six small changes (add a pump, move a limit, split a
  unit, find a mistake, translate, answer a question about the plant).
- `python3 scripts/evals.py <task> <folder>` tells pass or fail with the reason; a known good answer
  passes and a damaged one fails for every task, in check.sh.

**Done when:** check.sh is clean; nine tasks with a passing and a failing answer each; push.

**Out of scope:** Calling a model.
