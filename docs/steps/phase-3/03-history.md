# Phase 3 / 03 — History

**Goal:** Values and alarm events survive a restart and can be asked for.

**To do**
- Own files, no database (D-038): one append-only file per day with a checksum per record; a
  file cut in the middle of a record is read up to the last whole one and continued.
- Values are stored when they change by more than their last shown digit, on every change of
  quality, and at least every 10 minutes. Old days are deleted after `--keep` days (30).
- Queries: one tag, from, to, most points: minimum, maximum and last per slot, so that a peak
  is never lost.
- Alarm events in the same files; the engine continues from them after a restart (an
  acknowledged alarm stays acknowledged).
- `plantgate history <folder> TAG`: a table or CSV.

**Done when:** check.sh is clean; tests for a cut file, a wrong checksum, a restart in the
middle, a day change and a clock that jumps back; push.

**Out of scope:** Compression, replication, other databases.
