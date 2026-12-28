# plantgate

**A plant as a short text.** You, or an AI agent, write what the plant is: its equipment, how it
connects, what is measured and what must raise an alarm. plantgate derives the process screens,
the tag and alarm lists, a simulator and the checks from it, then collects live data and serves
the web UI from one binary.

> Status: planning is done, development starts with phase 0. Nothing here is usable yet.
> Plan: [docs/PROJECT.md](docs/PROJECT.md) · state: [docs/STATUS.md](docs/STATUS.md)

## Licence

Proprietary. Copyright (C) 2026 Mustafa Keceli. All rights reserved. No licence is granted;
see [LICENSE](LICENSE). The repository is visible only so that its automated checks can run.

## Limits

plantgate is not a PLC, not a safety system and not certified against any standard. Protection
and interlocks belong in the controller or the device.

## Development

Needs Rust stable.

```bash
bash scripts/setup.sh    # toolchain and a first build
bash scripts/check.sh    # fmt, clippy, tests, licence headers
cargo run -q -p plantgate-cli -- --help
```

Sessions follow [CLAUDE.md](CLAUDE.md); to continue the work see [docs/CONTINUE.md](docs/CONTINUE.md).
