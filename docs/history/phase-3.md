# phase-3 — history

## Handoff notes

### 01-collector — done (a76c671)
- What exists: `plantgate-runtime`: `Store` (`write`, `snapshot`, `changes(after, wait)`),
  `Reading { raw, time, quality }`, `Collector::start(&Plant, &Addresses, &Arc<Store>, period)`,
  `scan_once`; `plantgate read <path> [--device A=B]`.
- Next step will use: `Reading`, `Alarm::is_met`, `Millis`.
- Run: `cargo test -p plantgate-runtime`
- Decision: a refused block is divided until the wrong address is alone; what does not answer
  rests 1 to 30 s.
- Open: Modbus RTU on a serial port needs its own step; a gateway on TCP works with `--device`.
