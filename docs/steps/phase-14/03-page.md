# Phase 14 / 03 — Seen and entered on the page

**Goal:** Somebody sees in ten seconds what is due, does it, and writes it down with two clicks.

**To do**
- A page "Maintenance": due, soon, then the rest, each with a bar of what is used up, the last entry and its person;
  below it the entries of a machine. It prints like a report. English and Turkish, light and dark, a telephone.
- The faceplate of a machine shows its services. The bar at the top shows how many are due, apart from the alarms: a
  service is no alarm and never stands in their list.
- Who may acknowledge alarms may enter (`operate`, `admin`); `view` only looks. Without users it is as with alarms. Entering and
  taking back stand in the journal.
- `GET /api/services`, and a POST with the same protection as acknowledging; a tool for agents that only reads.
- Reports of a day or a month name what became due and what was done. Guide page.

**Out of scope:** Sending a reminder anywhere (D-123), pictures or files with an entry, work orders.

**Done when:** browser test with an entry, one taken back and a person who may only look; pictures looked at; push.
