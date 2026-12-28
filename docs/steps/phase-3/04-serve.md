# Phase 3 / 04 — `plantgate serve`

**Goal:** One process that collects, watches, stores and answers.

**To do**
- Own small HTTP/1.1 server on the standard library (D-039): GET, and POST for acknowledging
  and shelving only; limits on header size, connections and time; no file system behind it.
- Addresses: `/api/plant` (units, tags, screens), `/api/values`, `/api/alarms`,
  `/api/history?tag=`, `/screens/ID.svg` with live values, `/api/events` as server-sent events
  (changed values, alarm events). JSON written by an own small writer.
- Only on a loopback address until there is a sign-in (phase 4): anything else is refused.
  POST needs the right `Origin` and content type, so that a foreign page cannot send it; the
  `Host` header is checked against DNS rebinding.
- `plantgate serve <path> [--port N] [--data DIR] [--simulate]`; `--simulate` runs the simulator
  and its Modbus servers in the same process, so one command shows a living plant.
- No path from here to a device: the Modbus crate cannot write (D-028).

**Done when:** check.sh is clean; tests through a socket for every address, for broken and too
long requests, for a slow reader of the event stream; push.

**Out of scope:** The web UI, TLS, sign-in, other addresses than loopback.
