# Phase 12 / 03 — Kept longer than the values

**Goal:** Energy of last year is there although values are deleted after 30 days.

**To do**
- `serve` writes the amounts of each quarter of an hour into files of their own; `--keep` does not delete them.
- After a restart, a crash and a changed plant they go on without counting twice; what the server did not see is a gap.
- Chained by hashes like the history (D-055); `history --check`, `backup` and `restore` know them, and data folders of
  before still open.
- Size for a year and 50 meters is measured.

**Out of scope:** Values from before the first start; correction by hand.

**Done when:** a server that is killed at any moment counts nothing twice, in a test; push.
