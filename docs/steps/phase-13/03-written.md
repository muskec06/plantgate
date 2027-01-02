# Phase 13 / 03 — Written by themselves

**Goal:** The report of yesterday is there in the morning, and that of last year too.

**To do**
- `serve` closes each day shortly after its end, and a month after its last day; also after having been off: what is
  still recorded is caught up, what is not is told.
- The figures of every day are kept without an end, for all measures, states and alarms, so a month does not need values that
  `--keep` has deleted, and a report that is written into the plant later can look back.
- A closed day is never changed. Names and labels are those of that day.
- Chained by hashes like the history (D-055); `history --check`, `backup` and `restore` know them, and data folders of
  before still open. Size for a year and 5,000 tags is measured, and the work at midnight delays no scan.

**Out of scope:** Sending it anywhere (mail, chat, a share): that is a service outside and a decision of the user.

**Done when:** a server that is killed at any moment closes each day once, in a test; push.
