# Phase 15 / 01 — The plant at a moment

**Goal:** What every value and every alarm was at a moment of the past, out of what is recorded.

**To do**
- `stationowl_runtime::past`: opens the history at a time, gives all values and alarms as they stood, and goes on from there
  without reading the beginning again.
- What nobody saw is told and not filled in: a server that was off, a device that did not answer, a tag that the plant did
  not have then. Alarms are those that were recorded; nothing is calculated again with the limits of today.
- The end of a day of a gigabyte is found in about a second.
- `stationowl past <path> --data <folder> --at <time> [ids]`: what was on and what the values were; `--csv`.

**Out of scope:** The page (03), the server (02), the plant as it was written then: today's plant shows its past.

**Done when:** at every moment of a long random run with outages, restarts and a changed plant the answer is what was there;
mistakes made on purpose are found; push.
