# Phase 9 / 03 — MQTT, the packets

**Goal:** A crate `stationowl-mqtt` that subscribes and receives, without dependencies (D-100).

**To do**
- MQTT 3.1.1 as a client: connect (name, user, password), subscribe with QoS 0, publish received, ping,
  disconnect. Limits on the length of a packet and a topic; the time comes as an argument where it can.
- A small broker for tests and the simulator, on this computer only.
- The noise test of phase 8/07 for these packets: random bytes, one thing changed, cut and joined frames.
- A test in CI against a broker by others, pinned, as `modbus-test.py` does with pymodbus. It is a test
  program and no part of the product; its licence is looked up before it is used.

**Done when:** check.sh is clean; both sides talk to the other's broker in CI; mistakes put into the lengths on
purpose are found; push.

**Out of scope:** QoS 1 and 2, MQTT 5, TLS, Sparkplug; publishing anything to a broker that is not our own.
