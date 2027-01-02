# Phase 15 / 02 — Asked from a server

**Goal:** A page or an agent gets a moment, or an hour that goes by, from a running server.

**To do**
- `GET /api/values`, `/api/alarms` and `/screens/X.svg` with `at=<ms>`; the answer says that it is past and whether somebody was
  looking.
- A stream for a screen that begins at a time and goes by so many times faster; quiet hours are not waited for longer than
  a person likes to (find out what is good). It ends by itself where the record ends.
- Live values, scans and alarms are not disturbed while several people look at a busy day: measured with 5,000 tags.
- The tool for agents that reads values and alarms of a server takes a time. `stationowl render --data --at` writes the screens.

**Out of scope:** The page (03). Nothing here writes or acknowledges.

**Done when:** a stream shows at each moment what 01 says; load with somebody who looks; push.
