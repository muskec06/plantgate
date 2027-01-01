# Phase 10 — handoff notes

### phase-10/01-a-device-with-manners — done (f888c01)
- What exists: `tests/device` (`MANUAL.md`, `meter.py` with options for each bad manner, `meter.plant`), `scripts/device-test.py` (9 manners, in check.sh); `Client::read_patiently`, `Error::is_closed`, `Error::Station` in stationowl-modbus; `Device::ask` in `collector.rs`; `folder` in stationowl-cli.
- Next step will use: `meter.py` without `--sensor` sends 8000h for `M/TX`; `Block::values` in stationowl-runtime `plan.rs` gives None for `bad`; `source_row` in `parser.rs`.
- Run: `python3 scripts/device-test.py`
- Decision: D-107, D-108; the user agreed to `rustls` for 03. The program before this step failed 7 of the first 8 manners.
- Also corrected: `plan` and `apply` left out the requirements of a plant that was named without its folder; found by an agent (Sonnet) that connected the meter with the guide alone, at the second try.
- Open: a device that says nothing to a request that is too long stays `offline`; so do requests that take longer than 1 s.

### phase-10/02-no-value — done (49b5a41)
- What exists: `absent 0x8000` in the rows of both protocols; `Source::absent` (raw numbers) and `Source::value(raw)`, the one place where a raw number becomes a value; `Token::Hex`; `absents` in `parser.rs`; `bits` in stationowl-modbus; `read` names values outside their range, `--raw` points at the usual numbers.
- Next step will use: nothing of it; 03 begins in stationowl-mqtt.
- Run: `python3 scripts/device-test.py` (10 manners)
- Decision: D-109.
- Open: only the manual knows such a number, so `review` and `check` cannot ask for it.

## Steps of phase 10

| Step | Status | Commit |
| --- | --- | --- |
| [01-a-device-with-manners](../steps/phase-10/01-a-device-with-manners.md) — a simulated meter that behaves like real ones | done | f888c01 |
| [02-no-value](../steps/phase-10/02-no-value.md) — a number that means "no value" | done | 49b5a41 |
| [03-tls-line](../steps/phase-10/03-tls-line.md) — TLS for the MQTT client | done | 338a748 |
| [04-tls-live](../steps/phase-10/04-tls-live.md) — TLS in the plant | done | 9fb5596 |
| [05-phase-end](../steps/phase-10/05-phase-end.md) — report, what comes next | done | the one after 9fb5596 |
