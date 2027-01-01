# Phase 10 — handoff notes

### phase-10/01-a-device-with-manners — done (f888c01)
- What exists: `tests/device` (`MANUAL.md`, `meter.py` with options for each bad manner, `meter.plant`), `scripts/device-test.py` (9 manners, in check.sh); `Client::read_patiently`, `Error::is_closed`, `Error::Station` in stationowl-modbus; `Device::ask` in `collector.rs`; `folder` in stationowl-cli.
- Next step will use: `meter.py` without `--sensor` sends 8000h for `M/TX`; `Block::values` in stationowl-runtime `plan.rs` gives None for `bad`; `source_row` in `parser.rs`.
- Run: `python3 scripts/device-test.py`
- Decision: D-107, D-108; the user agreed to `rustls` for 03. The program before this step failed 7 of the first 8 manners.
- Also corrected: `plan` and `apply` left out the requirements of a plant that was named without its folder; found by an agent (Sonnet) that connected the meter with the guide alone, at the second try.
- Open: a device that says nothing to a request that is too long stays `offline`; so do requests that take longer than 1 s.
