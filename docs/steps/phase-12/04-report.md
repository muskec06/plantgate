# Phase 12 / 04 — The report

**Goal:** `stationowl energy <data>` says who took how much, by hour, day, shift, tariff or month.

**To do**
- Table and `--csv`; a summary by default; the same as `GET /api/energy` and as a tool for agents.
- What hangs on what follows from the connections, so an incomer and its feeders are not added together; the difference
  between them is shown as not measured.
- Amounts from power, gaps and restarts are marked in the row that they touch.

**Out of scope:** PDF, e-mail, reports by a timetable.

**Done when:** the feeders of `factory-supply` and the rest add up to the intake; push.
