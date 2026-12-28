# phase-8 — history

## Handoff notes

### 01-backup — done (cfaeb7a)
- What exists: `crates/plantgate-backup` (`pack`, `look`, `unpack`), `plantgate backup|restore`,
  a test that saves a running plant and goes on elsewhere with an unbroken chain.
- Next step will use: `cargo build --release`, `serve`; the archive should have `restore` in its guide.
- Run: `plantgate backup data saved.tar --plant <plant> && plantgate restore saved.tar elsewhere`
- Decision: D-063.
- Open: files over 8 GB (one day of history) are refused; nothing is compressed or encrypted.
