# phase-8 — history

## Handoff notes

### 01-backup — done (cfaeb7a)
- What exists: `crates/plantgate-backup` (`pack`, `look`, `unpack`), `plantgate backup|restore`,
  a test that saves a running plant and goes on elsewhere with an unbroken chain.
- Next step will use: `cargo build --release`, `serve`; the archive should have `restore` in its guide.
- Run: `plantgate backup data saved.tar --plant <plant> && plantgate restore saved.tar elsewhere`
- Decision: D-063.
- Open: files over 8 GB (one day of history) are refused; nothing is compressed or encrypted.

### 02-package — done (e83d68d)
- What exists: `scripts/package.sh` (static musl program, notices, service, install scripts),
  `scripts/package-test.sh`, `scripts/notices.py` (stops at a licence that is not allowed), CI job.
- Next step will use: `target/package/*.tar.gz`, `packaging/`.
- Run: `bash scripts/package.sh`
- Decision: D-064.
- Open: x86_64 only; not published; who may use it is still "nobody" by LICENSE.

### 03-docker — done (400f6f9)
- What exists: `packaging/Dockerfile` (`FROM scratch`, no root), `scripts/image.sh`, in the CI job.
- Next step will use: nothing of it.
- Run: `bash scripts/package.sh && bash scripts/image.sh` (needs Docker)
- Decision: D-065.
- Open: works on Linux only, because it shares the network of the host; not in any registry.

### 04-docs-site — done (ff73540)
- What exists: `docs/guide` (seven pages), `scripts/guide-test.py` (runs 30 commands and compares),
  `scripts/site.py` → `target/site`, all in check.sh.
- Next step will use: data folder as in `crates/plantgate-backup/src/lib.rs` (`is_ours`).
- Run: `python3 scripts/guide-test.py --update && python3 scripts/site.py`
- Decision: D-066.
- Open: the pages are English only; publishing waits for the user.
