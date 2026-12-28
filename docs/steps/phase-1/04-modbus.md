# Phase 1 / 04 — Modbus TCP

**Goal:** Own Modbus TCP framing, a server and a client, with no dependency.

**To do**
- New crate `plantgate-modbus` (std only): frame encode and decode for functions 1–4 and the
  exception replies. Writing functions are answered with "illegal function" (D-010).
- Register images: a map from station and area to values; encode a value by type, scale and
  offset, and back, high word first; saturate instead of wrapping.
- Server: threads, one per connection, with a limit on connections, a read timeout and strict
  length checks; binds to 127.0.0.1 unless told otherwise.
- Client: connect, read a block, timeout; block planning (joining neighbouring addresses) may
  wait for phase 3.
- Tests: known frames byte by byte, malformed and cut frames, every value type round trip,
  client against server over a local socket, a slow and a silent peer.

**Done when:** check.sh is clean; the tests pass; no input makes the server panic or allocate
more than one frame; push.

**Out of scope:** RTU, writing, TLS, the simulator.
