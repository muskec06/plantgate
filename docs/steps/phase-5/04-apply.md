# Phase 5 / 04 — Changing a running plant

**Goal:** A server takes a new model without losing history, alarm states or its readers.

**To do**
- `plantgate apply <new> --data <folder>` puts the model beside the history after `check`, `verify`
  and a shown plan; the running server takes it over. Nothing is taken over half.
- What stays keeps its value, alarm state, shelving and history; new alarms start with their delay;
  what is gone is closed in the journal.
- Pages load the new plant by themselves; the version is shown.
- `--back` returns to the revision before.
- It changes monitoring only; nothing is written to a device (D-010).

**Changed while doing it (D-053):** the model goes to the running server over HTTP instead of into
its folder: the server knows who asks and can refuse, and nobody has to wait for a file to be seen.

**Done when:** check.sh is clean; test: twenty changes under load without a lost scan of an
unchanged tag; push.

**Out of scope:** Several servers at once.
