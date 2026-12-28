# Phase 5 / 03a — What a change does

**Goal:** `plantgate plan <old> <new>` shows in few lines what a changed model means.

**To do**
- Compares two models by id: tags, alarms, sources, equipment, connections, screens, texts; added,
  taken away, changed from what to what. A renamed thing is found by its source address.
- Consequences first: history that goes on or ends, addresses that are read anew, requirements that are no longer met, new findings of `review`.
- Short by default, `--all`; no difference gives one line and exit code 0.

**Done when:** check.sh is clean; golden tests for every kind of change; push.

**Out of scope:** Doing it; the running server (03b).
