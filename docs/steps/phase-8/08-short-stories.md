# Phase 8 / 08 — Every short story of an alarm and of a command

**Goal:** The alarm engine and the command desk are small machines with few events. Instead of the stories
somebody thought of, every sequence of events up to a length is run, and after each event the rules that must
always hold are looked at.

**To do**
- Alarm engine (`stationowl-runtime`, `alarms.rs`), one alarm with a delay and a deadband. Events: the condition
  holds, it is over, time passes (less and more than the delay), acknowledge, shelve, unshelve, the shelf runs
  out. Rules: an alarm that was active is never normal again without an acknowledgement; no event is written
  twice for one change; a shelved alarm is still watched and recorded, but calls nobody, and comes back as what
  it would have been; replaying the written events gives the same state.
- Command desk (`stationowl-command`, `desk.rs`), one equipment and two sessions. Events: select, confirm, leave,
  time passes (before and after the limit), a condition changes, the state on the equipment changes. Rules:
  nothing is written without a select and a confirm by the same session within the time and with its conditions
  good at both looks; one command at a time for an equipment; every select ends in exactly one outcome.
- Tests without a dependency: a list of events, all sequences up to length N by counting; a failure prints the
  sequence as one line that a test can take as it is.
- N is the largest length that keeps `scripts/check.sh` fast.

**Done when:** check.sh is clean; one rule of each machine, broken on purpose, is found and printed as a
sequence; what the run found in the real code is corrected or a decision; the handoff note says N, the number of
sequences and the time of both; push.

**Out of scope:** Alarms that depend on each other; the wire between the desk and the program that writes;
sequences longer than N; any claim of safety or of a standard (D-010).
