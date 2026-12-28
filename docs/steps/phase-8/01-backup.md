# Phase 8 / 01 — Backup and restore

**Goal:** A running plant is saved into one file and stands on another computer from it.

**To do**
- `plantgate backup <data folder> <file>` while the server runs: history, revisions, journal, users;
  a list of contents with a hash of each file; written beside and renamed.
- `plantgate restore <file> <new folder>`: checks every hash first, never writes into a folder that has
  something in it; `--check` only looks.
- No new dependency: a plain container of our own or tar, whichever needs less code.

**Done when:** check.sh is clean; tests: backup during writing, restore, serve from it, a damaged file is refused; push.

**Out of scope:** Backups on a schedule, other computers.
