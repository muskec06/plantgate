# phase-2 — history

## Handoff notes

### 04-modbus — done (a625b1c)
- What exists: `plantgate-modbus`: `Server::start(addr, Stations)`, `update(|stations| …)`,
  `Image::{set, set_bit}`, `Client::{connect, read}`, `encode/decode/registers` for values,
  `Area::from_word`.
- Next step will use: `Server`, `Image`, `encode` with `Plant.sources` and `Simulation::value`.
- Run: `cargo test -p plantgate-modbus`
- Decision: D-028 reading only, D-029 saturate and refuse.
