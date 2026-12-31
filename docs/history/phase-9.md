# Phase 9 — handoff notes

### phase-9/01-word-order — done (4baecd4)
- What exists: `WordOrder` and `Source::encoding` in stationowl-core `model/mod.rs`, `order abcd|cdab|badc|dcba` after TYPE in `parser.rs` (`source_row`), `ordered` in stationowl-modbus `value.rs`.
- Next step will use: `decode(words, value_type, order, scale, offset)`; `ordered` turns registers for any number of words, so types of 64 bits fit.
- Run: `python3 scripts/modbus-test.py` (22 values, all four orders against pymodbus)
- The energy meter of `examples/solar-small` answers in `cdab`; golden files of unchanged plants are identical.
- Open: nothing warns about a wrong order; that is what `read --raw` is for.
