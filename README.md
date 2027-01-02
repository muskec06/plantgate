# stationowl

**A plant as a short text.** You, or an AI agent, write what the plant is: its equipment, how it
connects, what is measured and what must raise an alarm. stationowl derives the process screens,
the tag and alarm lists, a simulator and the checks from it, then collects live data and serves
the web UI from one binary.

> Status: in development, not released. It works against the built-in simulator; no real device was
> read yet. It only reads devices: commands go to the simulator alone,
> by a program of their own.
> What is missing for a release: [docs/RELEASE.md](docs/RELEASE.md) ·
> plan: [docs/PROJECT.md](docs/PROJECT.md) · state: [docs/STATUS.md](docs/STATUS.md)

```
unit HPU "Hydraulic power unit" medium oil
  node header "Pressure header"
  tank T1 "Oil tank" volume 800 l
  pump P1, P2 "Main pump" mode duty-standby from T1 to header
  measure pressure PT1 "Header pressure" on header range 0..200 bar
  alarm PT1 < 120 bar priority high deadband 2 bar "Header pressure low"
```

![Process screen of a hydraulic power unit after the main pump has failed](docs/images/HPU.svg)

This screen is derived from [the text of the plant](examples/hydraulic-unit/plant.plant) and shows
the simulated plant ten seconds after its main pump has tripped. Nobody placed a symbol.

![The same screen in the browser, with its important values beside it](docs/images/page.png)

In the browser it lives: what flows in the plant moves on the screen, and the values that matter
stand large beside it. Which ones those are follows from the alarms in the text.

To begin: [a first plant](docs/guide/1-first-plant.md). The language on one page:
[docs/CARD.md](docs/CARD.md).

## What works

```bash
stationowl check examples/hydraulic-unit          # located mistakes and one summary line
stationowl stats examples/solar-small             # what the plant consists of
stationowl tags examples/pump-station --csv       # tag list; alarms works the same way
stationowl review examples/hydraulic-unit         # what is allowed but unwise: crowded screens, chattering alarms
stationowl verify examples/hydraulic-unit         # its requirements, run in the simulator
stationowl plan old.plant new.plant               # what a changed model means, and what differs
stationowl template feeder-relay > feeder-relay.plant   # usual electrical devices, to copy beside a plant
stationowl sim examples/hydraulic-unit --scenario examples/hydraulic-unit/pump-fault.scenario
stationowl sim examples/solar-small --serve       # the simulated devices on Modbus TCP and MQTT
stationowl render examples/hydraulic-unit --at 60 # its screens as SVG, with simulated values
stationowl serve examples/hydraulic-unit --simulate --data data   # a living plant on 127.0.0.1:8420
stationowl user add data ada admin                # from now on everybody signs in there
stationowl plan new.plant --server 127.0.0.1:8420  # against the plant that runs there, active alarms first
stationowl apply new.plant --server 127.0.0.1:8420 --user ada --reason "more margin"  # it runs that from now on; --back
stationowl mcp plants                            # the commands that only look, as tools for an AI agent
stationowl revisions data                         # what was applied, by whom, why; finds files changed later
stationowl history data HPU/PT1                   # what it has recorded
stationowl energy plant --data data --by shift    # who took how many kWh, and what no meter measured
stationowl report plant --data data DAILY         # the last day that is over: what stands out, alarms, hours, outages
stationowl backup data saved.tar --plant examples/hydraulic-unit   # while it runs
stationowl restore saved.tar elsewhere            # after a look at every hash
stationowl explain P1009                          # what a code means and how to fix it
```

From a checkout, `cargo run -q -p stationowl-cli --` stands for `stationowl`.

## Examples

Invented plants. The numbers come from `scripts/readme-numbers.py`.

<!-- examples:begin -->
| Example | Source lines | Units | Equipment | Tags | Alarms |
| --- | ---: | ---: | ---: | ---: | ---: |
| [factory-supply](examples/factory-supply) | 174 | 31 | 39 | 159 | 57 |
| [hydraulic-unit](examples/hydraulic-unit) | 59 | 2 | 18 | 17 | 15 |
| [pump-station](examples/pump-station) | 39 | 4 | 14 | 18 | 11 |
| [solar-small](examples/solar-small) | 44 | 37 | 37 | 427 | 75 |
| [well-field](examples/well-field) | 31 | 4 | 6 | 16 | 6 |
<!-- examples:end -->

## How much is written

<!-- size:begin -->
Lines and words of a plant as it is written here, and of the same plant as lists of tags and alarms and as
screens with one line for each symbol, pipe, value and text. stationowl makes both sides
(`scripts/size.py`); no other product is measured, and lines are not hours.

| Example | Written | Lists and screens, equal units once | Lists and screens, all |
| --- | ---: | ---: | ---: |
| factory-supply | 174 / 1599 | 546 / 5012 | 677 / 7111 |
| hydraulic-unit | 59 / 773 | 159 / 1447 | 167 / 1545 |
| pump-station | 39 / 348 | 104 / 996 | 118 / 1211 |
| solar-small | 44 / 369 | 219 / 1737 | 1313 / 14357 |
| well-field | 31 / 283 | 62 / 588 | 72 / 744 |

One more pump in the pump station: 1 line changes here, and 4 tags, 2 alarms and 47 lines of the screen are new or stand elsewhere there.
<!-- size:end -->

## Documentation

The guide begins with [a first plant](docs/guide/1-first-plant.md); the language is in
[docs/LANGUAGE.md](docs/LANGUAGE.md). Every command in the guide is run by a test, which compares
what it says. `python3 scripts/site.py` makes static pages of all of it in `target/site`, with the
playground; they are not published.

## Package

`bash scripts/package.sh` makes `target/package/stationowl-<version>-x86_64-linux.tar.gz`: one static
program for Linux, a systemd service without rights that it does not need, licences and examples.
CI installs it in an empty container and on a machine with systemd, reads a value and takes it away
again. It is not published. `bash scripts/image.sh` makes a container image of the same program; how
to run it stands in [packaging/Dockerfile](packaging/Dockerfile).

## Playground

`bash scripts/playground.sh` makes a folder of static files, `target/playground`: the language, the
screens and the simulator in a browser, without a server. As a trial
it is [a page of this repository](https://muskec06.github.io/plantgate/) (`.github/workflows/pages.yml`). To look at it on this computer: `python3 -m http.server -d target/playground`.

## For agents

`stationowl mcp <folder>` gives an AI agent the commands that only look, over the Model Context
Protocol; none of them changes a running plant. `stationowl card` prints the language on one page:

<!-- card:begin -->
[docs/CARD.md](docs/CARD.md): 150 lines, 1790 words, 10257 bytes.
<!-- card:end -->

Fourteen tasks in `evals/` were given to agents, each three times. Nine are small: build a plant from a
description, change one, find mistakes, answer a question. Five are harder: `find-cause` (what failed,
from a log), `choose-parts` (from a price list, against requirements), `move-old-lists` (old lists and
letters that contradict them), `shorten-wells` (a long plant made short, with nothing changed) and
`change-solar-plant` (five changes at once). A program judges the result (`scripts/evals.py`).

<!-- agents:begin -->
**claude-opus-5-6** (claude-code, 2026-12-29): 41 of 41 runs passed.

| Task | Passed | Not counted | Tool calls | Thousand tokens | Seconds |
| --- | ---: | ---: | ---: | ---: | ---: |
| add-language | 3 of 3 |  | 5 | 15 | 17 |
| add-pump | 3 of 3 |  | 3 | 11 | 11 |
| answer-question | 3 of 3 |  | 5 | 12 | 14 |
| build-hydraulic-unit | 2 of 2 | 1 | 5 | 21 | 33 |
| build-pump-station | 3 of 3 |  | 3 | 15 | 25 |
| build-solar-plant | 3 of 3 |  | 4 | 16 | 22 |
| change-solar-plant | 3 of 3 |  | 7 | 31 | 35 |
| choose-parts | 3 of 3 |  | 4 | 14 | 91 |
| find-cause | 3 of 3 |  | 6 | 23 | 69 |
| find-mistakes | 3 of 3 |  | 4 | 11 | 12 |
| move-limit | 3 of 3 |  | 3 | 11 | 11 |
| move-old-lists | 3 of 3 |  | 4 | 18 | 37 |
| shorten-wells | 3 of 3 |  | 6 | 28 | 30 |
| split-unit | 3 of 3 |  | 3 | 14 | 15 |

**claude-sonnet-5-6** (claude-code, 2026-12-29): 41 of 41 runs passed.

| Task | Passed | Not counted | Tool calls | Thousand tokens | Seconds |
| --- | ---: | ---: | ---: | ---: | ---: |
| add-language | 3 of 3 |  | 4 | 17 | 14 |
| add-pump | 3 of 3 |  | 3 | 11 | 8 |
| answer-question | 3 of 3 |  | 5 | 12 | 9 |
| build-hydraulic-unit | 3 of 3 |  | 4 | 17 | 26 |
| build-pump-station | 3 of 3 |  | 6 | 18 | 33 |
| build-solar-plant | 3 of 3 |  | 4 | 16 | 19 |
| change-solar-plant | 2 of 2 | 1 | 9 | 29 | 44 |
| choose-parts | 3 of 3 |  | 5 | 15 | 96 |
| find-cause | 3 of 3 |  | 6 | 24 | 147 |
| find-mistakes | 3 of 3 |  | 4 | 11 | 12 |
| move-limit | 3 of 3 |  | 3 | 12 | 7 |
| move-old-lists | 3 of 3 |  | 3 | 19 | 34 |
| shorten-wells | 3 of 3 |  | 5 | 18 | 23 |
| split-unit | 3 of 3 |  | 3 | 13 | 12 |
<!-- agents:end -->

Medians of the runs. Tokens are the card, the brief and the work, without what the agent program
itself carries. What these numbers do not say:
- The tasks were written by the makers of stationowl. That all pass, the harder ones too, means that they
  do not tell good from better, not that every plant comes out right. In most of them the agent can
  see for itself whether it is right: `check`, `verify`, `plan` and the simulator say so.
- The seconds depend on the computer: up to 20 agents ran on 4 cores at once, and the first two runs of
  `choose-parts` and some others used a slower build of the program.
- The agents were started inside of this repository, so they also saw its working rules (CLAUDE.md,
  which does not explain the language). Every command was looked through: none read an answer.
- A run that touched anything outside of its folder is not counted, though the results of both were
  right: one put a temporary copy elsewhere, one replaced `/dev/null` by mistake and made it again.
- `shorten-wells` and `change-solar-plant` were done twice. The first time every agent copied a template
  or wrote units out, because the language had no other way; the language was changed, and the
  numbers here are from afterwards.
- Two first runs of `build-hydraulic-unit` failed, because the brief did not name the commands that
  the examiner wanted. One first run of `move-old-lists` failed, because a letter could be read in two
  ways. Both briefs were corrected, and all runs of these tasks are from afterwards.

## Load

`stationowl serve` measured by `scripts/load-test.py`. The devices are the built-in simulator in a
second process on the same computer; no real device and no network is part of it.

<!-- load:begin -->
One minute on 2027-01-02, 4 cores of Intel(R) Xeon(R) Processor @ 2.10GHz, Linux 6.18.44-fc-v5796:

| | |
| --- | --- |
| Tags, all good at the end | 5000 of 5000 on 8 devices |
| Scans, one each second and device | 480 of 480, 0 late |
| Values that changed | 2469 per second |
| Processor | 1.5 % of one core |
| Memory, at most | 30.2 MB |
| History on disk | 45.1 MB per hour |
| From reading a value to a client | 79 ms median, 104 ms for 99 % |

With 20 changes of the plant (`stationowl apply`) within 60 seconds: 480 of 480 scans, 0 late; 55.7 MB at most.

Over 25 minutes, while the same computer also ran other tests: 12000 of 12000 scans, 0 late; 22.1 MB after the first minute and 22.1 MB at the end.

The same values from 8 MQTT brokers, 60 seconds, a message for each value and second: 5000 of 5000 good at the end, 2.6 % of one core, 28.4 MB at most, 95 ms median to a client. Over TLS: 5000 of 5000, 2.2 %, 31.9 MB, 101 ms.
<!-- load:end -->

## Licence

Proprietary. Copyright (C) 2026 Mustafa Keceli. All rights reserved. No licence is granted;
see [LICENSE](LICENSE). The repository is visible only so that its automated checks can run.

## Limits

stationowl is not a PLC, not a safety system and not certified against any standard. Protection
and interlocks belong in the controller or the device.

## Development

Needs Rust stable.

```bash
bash scripts/setup.sh    # toolchain and a first build
bash scripts/check.sh    # fmt, clippy, tests, licence headers
cargo run -q -p stationowl-cli -- --help
```

Sessions follow [CLAUDE.md](CLAUDE.md); to continue the work see [docs/CONTINUE.md](docs/CONTINUE.md).
