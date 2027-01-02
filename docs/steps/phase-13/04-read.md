# Phase 13 / 04 — Read and printed

**Goal:** Somebody opens the report of yesterday, reads it in a minute and prints it or keeps it as PDF.

**To do**
- A page with the list of reports and one of them: first what stands out (most frequent alarms, the longest outage,
  what was not seen), then the tables. English and Turkish, light and dark, a telephone.
- A style for paper: A4, no menus, heads of tables on every sheet, name of the plant, time and page; PDF comes from the
  browser, so no new dependency.
- `stationowl report <path> --data <folder> [name] [--of 2027-01-02] [--csv]`, `GET /api/reports`, a tool for agents.
- It says that the values of a simulated plant are calculated. Guide page.

**Out of scope:** Editing or signing a report, a PDF written by the program.

**Done when:** browser test also of the printed form; pictures looked at; push.
