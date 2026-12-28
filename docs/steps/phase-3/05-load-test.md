# Phase 3 / 05 — Load test

**Goal:** Measured numbers for the acceptance line of PROJECT.md §6.

**To do**
- `scripts/load-test.py`: makes a plant with 5,000 tags on several devices, runs the served
  simulator and `plantgate serve` as two processes, and measures for one minute: scan period
  kept (share of late scans), CPU and memory of the serving process, size of the history, delay
  of the event stream. Results as text and JSON in `results/`, with the machine they ran on.
- Repair what the numbers show.

**Done when:** check.sh is clean; the script runs in about a minute in this container; the
results are committed and the README names them; push.

**Out of scope:** Comparisons with other products.
