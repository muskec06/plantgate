# Phase 8 / 07 — Whatever comes over the line

**Goal:** A real device and a real line send what nobody wrote by hand: cut frames, wrong lengths, other
function codes, noise. The frame code answers each with a value or a refusal, never with a panic and
never by waiting for bytes that will not come.

**To do**
- A small generator with a seed, written in the test (no dependency): random bytes; valid requests and
  answers with one thing changed (a length, a count, the function code, the unit, a byte cut off or added).
- Properties of `Header::decode`, `Request::decode` and of the decoding of answers in the client: no panic;
  a refusal names its reason; what `encode` writes, `decode` reads back.
- The same against the server of `stationowl sim --serve`: after any such frame it answers the next request.
- A failure prints the seed and the bytes in hex on one line; `scripts/check.sh` runs a fixed seed with a
  count that keeps it fast, CI a longer run with a seed that it prints.

**Done when:** check.sh is clean; a mistake put into the length check on purpose is found; the handoff note
says how many frames ran and how long it took; push.

**Out of scope:** Modbus RTU and serial lines; timing and reconnecting of the collector; other protocols.
