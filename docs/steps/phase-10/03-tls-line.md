# Phase 10 / 03 — TLS for the MQTT client

**Goal:** `stationowl-mqtt` speaks to a broker over TLS and trusts nobody without a reason.

**To do**
- `rustls` with `ring` (became `aws-lc-rs`, D-110), pinned (the user agreed, 2026-12-31): decision with the fallback, licences in the package's
  notices, size of the binary before and after; not in the playground, not in stationowl-core.
- The certificate of the broker is checked against its name and against an authority from a file or the system.
  There is no switch that leaves the check out.
- Our own broker with TLS for tests, with certificates made while the test runs; no key in the repository.
- Against amqtt with TLS in `scripts/mqtt-test.py`.

**Done when:** a wrong name, an expired certificate, an unknown authority and a broker without TLS are refused,
each with a message that says which; check.sh and CI are green.

**Out of scope:** certificates of the client, TLS for the web server.
