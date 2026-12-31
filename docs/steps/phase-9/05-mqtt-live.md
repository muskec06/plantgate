# Phase 9 / 05 — MQTT values on the screen

**Goal:** Values of a broker behave like those of Modbus: quality, alarms, history, trends.

**To do**
- One thread for each broker in the collector; back again after a break with the pauses that Modbus has.
- Quality: `offline` when the broker is gone or a value is older than `stale`; `bad` when the payload is no
  number, no JSON, or lacks the field. A stored message follows D-101.
- User and password from environment variables, never in a log or an answer; a note at the start when they
  would go over the network unprotected.
- `serve` and `sim --serve` start the small broker and publish; `--device` leads to another address, as before;
  a changed plant (`apply`) keeps the connections that stay.
- Load: 5,000 tags at 1 s as with Modbus, measured by the script that is there.

**Done when:** check.sh is clean; a test for each quality, the broker that dies and comes back, and a silent
sensor; seen in the browser test; push.

**Out of scope:** TLS, discovery, sending commands, being a broker for others.
