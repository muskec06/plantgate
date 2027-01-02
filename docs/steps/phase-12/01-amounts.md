# Phase 12 / 01 — Amounts from readings

**Goal:** Kilowatt-hours between two times, from a counter or from power, and how sure they are.

**To do**
- A crate of its own, `stationowl-energy`, without clock and disk: readings with time and quality in, amounts out.
- From a counter: the difference of two readings. A counter that went back (new device, reset, overflow) is a new
  beginning and is told, never a negative or a huge amount.
- From a measured power where there is no counter (a feeder relay): added up over time, and marked as such.
- A gap: a counter knows what went through meanwhile but not when; power does not know. Say how much of the time was
  seen; nothing is filled in silently.
- Taken and given energy are two amounts; also reactive energy, and its share of the active one.

**Out of scope:** Prices, and limits of a law or a grid company.

**Done when:** gaps, restarts and both directions are right by hand calculation; mistakes made on purpose are found; push.
