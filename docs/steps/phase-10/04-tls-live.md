# Phase 10 / 04 — TLS in the plant

**Goal:** A plant names a broker with TLS, and a password no longer goes over the network as it is.

**To do**
- `source mqtt tls "broker.example:8883"`; port 8883 without one; the file of an own authority is an option of
  `serve` and `read`, not part of the plant.
- The simulator plays such a broker; `serve` warns only where a password goes without TLS.
- An expired or wrong certificate: the values are `offline`, and the error output says why, once.
- Size of the package before and after (3.7 MB, expected 6.9 MB).
- Language, card, guide 8, the service of the package; load again with TLS.

**Done when:** `serve` with a password over TLS works against amqtt; check.sh and CI are green.
