# Phase 14 / 01 — A service in the plant

**Goal:** The plant says what has to be done on a machine, and after how much use or time.

**To do**
- One line: `service GREASE "Grease the bearings" on D every 2000 h or 5000 starts or 6 months`; one to three limits,
  and what comes first counts. Works in a template, so every drive of a kind has it.
- Hours and starts belong to the equipment: a counter of hours that the device sends, else the time in `running` or `on`
  of its state; starts only from a state. Nothing of it is written twice. Missing or doubtful is a located mistake.
- `soon` with a part of the limit, 10 % without a word; printed plant, `plan`, both languages, ids such as `UTIL/D2/D/GREASE`.
- Language page, card, diagnostics, golden tests. A plant without the word gives identical output.
- `factory-supply` gets services for drives and breakers; the intervals are invented and say so.

**Out of scope:** Limits out of temperature or vibration, parts, prices, who does the work.

**Done when:** a service is one line; every mistake is located; push.
