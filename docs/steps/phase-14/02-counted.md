# Phase 14 / 02 — Counted, and written down when done

**Goal:** For each service how much is used up since it was done last, and how sure that is.

**To do**
- Code without clock and disk: figures of the days, the counter and the entries in; used, left and state (`ok`, `soon`,
  `due`, `unknown`) out. Sums end with the last closed day (D-126); a counter of the device is taken as it is now.
- An entry: service, time, person, a note if wanted, and the reading of the counter if somebody knows it. It can be of an
  earlier day. A wrong one is taken back by a second entry; nothing is changed or deleted.
- Entries are kept without an end, chained (D-055); `history --check`, `backup` and `restore` know them.
- Without an entry it counts since the first day on record and says so. A counter that starts again (another device) is no
  service and loses no hours. What nobody saw is told beside the figure: "at least".
- `stationowl service <path> --data <folder>` lists what is due first, also as CSV; `--done` writes an entry.

**Out of scope:** The page; a forecast of the day on which it will be due.

**Done when:** right by hand calculation with a gap, an exchanged device, an earlier date and an entry taken back; mistakes
made on purpose are found; push.
