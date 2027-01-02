# Phase 12 / 02 — Local time, shifts and tariffs

**Goal:** The plant says when a day, a shift and a tariff begin where it stands.

**To do**
- The offset from UTC stands in the plant, and by choice the summer time of the EU; no data base of time zones.
- Shifts and tariff periods by time and weekday, also over midnight; each of the two covers a day without overlap, and
  a hole is told by `check`.
- Which day a night shift belongs to is decided and written down.
- A word for a counter that counts what is given, not taken (a meter has one of each); which sign of a power is which.
- Language page, card, diagnostics, golden tests. A plant without these words gives identical output and days in UTC.

**Out of scope:** Holidays, rotas of people, prices.

**Done when:** the two days when the clock is changed have 23 and 25 hours in a test; push.
