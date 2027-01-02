# The `.plant` language

One statement per line. Lines indented below a line belong to it. `#` starts a comment.
A plant is one `.plant` file, or a folder of them read in name order. Declaration order inside
the plant does not matter for looking names up.

```
plant "Hydro unit 1"

unit HPU "Hydraulic power unit" medium oil
  node header, servo
  tank T1 volume 800 l
  pump P1, P2 mode duty-standby from T1 to header
  accumulator A1..A4 on header
  valve Y9 "Main valve" from header to servo
  measure pressure PT1 on header range 0..200 bar
  measure hours H1, H2 on P1, P2
  state RUN1 on P1 values stopped, running, fault
  alarm PT1 < 120 bar priority high delay 5 s "Header pressure low"
  alarm RUN1 == fault "Pump fault"

source modbus tcp "10.0.0.5:502" station 1
  HPU/PT1 input 100 u16 scale 0.1
```

`stationowl check <path>` reports mistakes, `stationowl review <path>` what is allowed but unwise, `stationowl explain <code>` says how to fix one.

`stationowl verify <path>` checks the requirements in the `.req` files beside the plant:

```requirement
requirement HPU_02 "When the duty pump fails the other one holds the pressure" source "Spec 2.2"
  at 300 s trip HPU/P1
  from 300 s to 900 s expect HPU/PT1 > 120 bar        # all the time; reach: at least once
  from 300 s to 302 s raise HPU/RUN1/fault            # the alarm is raised in this window
  alarm HPU/PT1 < 100 bar priority urgent             # there is one at this limit or before it
  screen HPU shows HPU/PT1, HPU/LT1
  condition HPU/P1 start needs HPU/LT1 > 10 %         # it is held back at least until then
```

Every requirement starts with a plant at rest and runs for itself.

## Words
- **Name**: a letter, then letters, digits and `_`. English letters only.
- **Text** in quotes: labels and alarm texts, any language.
- **Translation**: any text in quotes or state value may be followed by a language code and the same
  in that language: `"Main pump" tr "Ana pompa"`, `values stopped tr "duruyor", running`. It belongs
  to the text, so it is written once and holds wherever the text is used. Ids stay as they are.
- **Number**: `12`, `-5`, `0.1`; the unit follows after a space: `120 bar`.
- **List**: `P1, P2`. **Range**: `A1..A4`, `INV01..INV35`. Both can be mixed.
- **Id**: the path of names, `GEN/HPU/PT1`. It is the tag name everywhere.
- A name is looked up in its own unit, then in the units around it, then in the plant. From
  anywhere else write the path: `HPU/PT1`.
- After the names, clauses may come in any order; the label is any quoted text on the line.

## Statements
`[ ]` is optional, `|` means one of them.

| Statement | Where |
| --- | --- |
| `plant "label"` | top, once |
| `unit NAME ["label"] [medium MEDIUM] [screen own\|inline]` + indented statements | top, unit |
| `node NAMES ["label"] [HINT]…` — a junction such as a header | unit |
| `KIND NAMES ["label"] [from IDS] [to IDS] [on IDS] [medium MEDIUM] [key value]… [HINT]…` | unit |
| `connect IDS to IDS [medium MEDIUM]` | top, unit |
| `time utc OFFSET [summer eu]` — the local time of the plant | top, once |
| `shift\|tariff NAME ["label"] HH:MM..HH:MM [DAYS]` | top |
| `report NAME ["label"] each day\|month [of UNITS] [values MEASURES]` | top |
| `measure QUANTITY NAMES ["label"] [on IDS] [range LOW..HIGH UNIT] [given]` | unit |
| `state NAMES ["label"] [on IDS] [values NAMES]` | unit |
| `alarm IDS OP LIMIT "text" [priority PRIORITY] [name NAME] [delay N s] [deadband N UNIT]` | top, unit |
| `service NAME "what to do" on IDS every LIMIT [or LIMIT]… [soon N %]` | top, unit |
| `template NAME ["label"] [medium MEDIUM] [screen own\|inline]` + the indented statements of a unit | top |
| `use TEMPLATE [x COUNT] [as NAME] ["label"] [screen own\|inline] [offset\|step station\|address N]… [device "device"]` + indented statements of a unit | top, unit |
| `set IDS CHANGE…` | top, unit |
| `allow RULE [on IDS] "reason"` — a finding of `stationowl review` that is meant to be so | top, unit |
| `source modbus tcp\|rtu "device" [station N]` + indented rows | top, unit |
| `source mqtt "broker"` + indented rows | top, unit |
| `command modbus tcp\|rtu "device" [station N]` + indented rows | top, unit |
| `condition IDS COMMANDS needs ID OP LIMIT "reason"` | top, unit |

- **KIND**: tank, pump, valve, motor, accumulator, cylinder, filter, cooler, heat-exchanger,
  generator, breaker, inverter, transformer, disconnector, earthing-switch, drive (frequency
  converter), meter, generic.
- `breaker Q1, Q2 from BB to T1, T2` joins each of the two to both transformers. Feeders get a line each.
- **MEDIUM**: oil, water, air, power, signal. A unit's medium holds for the connections written
  in it and in its nested units.
- **from / to** give the flow direction; **on** attaches without one. Several names connect each
  to each.
- **HINT** corrects the derived screen: `place left|right|top|bottom` (first or last column, upper
  or lower end of the column) and `order N` (those of one column with a number stand in that
  order). There are no coordinates.
- **screen** of a nested unit: `own` shows it as a tile that has its own screen, `inline` draws it
  whole. Without it the size of the unit around it decides.
- **key value** is any lower-case word with a number, word or text: `volume 800 l`.
- **QUANTITY** and its units, default first: pressure `bar`; level `%`; temperature `C`;
  flow `l/min` `m3/h`; speed `rpm`; power `kW` `MW`; apparent-power `kVA` `MVA`;
  reactive-power `kvar` `Mvar`; power-factor `pf`; distortion `%`; voltage `V` `kV`; current `A` `kA`;
  frequency `Hz`; position `%` `mm`; hours `h`; energy `kWh` `MWh`;
  reactive-energy `kvarh` `Mvarh`; irradiance `W/m2`.
  A value in `%` has the range 0..100 unless written.
- **power-factor** has no unit; `pf` stands where one is written and shown: `range -1..1 pf`, `< 0.9 pf`.
  Devices differ in what its sign means, so the value is shown as it comes. **distortion** is the
  harmonic distortion (THD) of a voltage or current; give it a range, since 0..100 % is far too wide.
- **given** makes an energy or a reactive energy the counter of what goes against the arrows, as the second counter
  of an energy meter does. A power needs no such word: below zero it goes against them.
- **time**, **shift**, **tariff** divide reports on energy. `time utc +03:00` is how far the clock there is from UTC,
  in winter; `summer eu` adds an hour from the last Sunday of March to that of October. Without it days are those of UTC.
  `shift NIGHT "Night" 22:00..06:00 mon..fri` begins on each of these days, every day without them, in quarters of an
  hour. Past midnight it goes on into the next morning and counts for the day on which it began. A second line with
  the same name adds hours. No two shifts, and no two tariffs, at one time (P1028); tariffs cover the week (P1030).
- **report** NAME is written by the server after each day or month of the local time, and kept. It tells of energy, alarms,
  hours and starts of machines and devices that did not answer; `values` names measures of which it also tells the
  lowest, the mean and the highest value, and `of` leaves out everything that is not in these units.
- **service** is what has to be done on an equipment: `service GREASE "Grease the bearings" on P1 every 2000 h or
  5000 starts or 6 months`. It is due when the first of its limits is reached. **LIMIT** is a whole number of `h`, `starts`, `closings`
  (of a switch), `days`, `weeks`, `months` or `years`; one of use, one of starts or closings, one of the calendar. Hours are those
  of a counter of hours on the equipment, or else of a state with `running` or `on`; starts come from such a state, closings
  from `closed`. What does not run by itself names what does: `service ELEMENT "Change the element" on F1 every 4000 h of P1`.
  `soon 10 %` is when it is told beforehand, and stands for nothing else. The id is that of the equipment and the name,
  `P1/GREASE`; in one place a template has other limits with `set P1/GREASE every 500 h`. A service is no alarm.
  `stationowl service <path> --data <folder>` says how much of each limit is used up, and writes down that it was
  done (`--done --by NAME`). Without an entry it counts from the first day on record; the sums end with the last closed day.
  The page, `/api/services` and the tool `running_services` tell the same, a report what became due and what was done.
- **on** of a measure or state: one owner for all names, or one for each; without it the unit
  owns them.
- **values** of a state count from 0; without them `off, on`.
- **OP**: `<` `<=` `>` `>=` for measures, `==` `!=` for both. The limit of a state is one of its
  values. A limit without a unit is in the measure's unit.
- **PRIORITY**: low, medium (default), high, urgent.
- An alarm's id is its tag's id and a name: `low` for `<`, `high` for `>`, the value for `==`.
  A second one in the same direction needs `name`: `alarm PT1 < 90 bar name low_low "…"`.

## Source rows
`IDS AREA ADDRESS [TYPE or bit N] [order O] [scale N] [offset N] [absent N]`

- **AREA**: input, holding (registers); coil, discrete (single bits, no type).
- **ADDRESS** counts from 0, as on the wire. **TYPE**: u16, i16, u32, i32, f32 (two
  registers), u64, i64, f64 (four; a count above 2^53 loses its last digits). `bit N` (0..15) takes one bit of a register and needs no type.
- **O** is how the bytes of two registers follow each other, `a` the highest: `abcd` (high word
  first, what counts without `order`), `cdab` (low word first), `badc`, `dcba` (the bytes of each word
  swapped too). With four registers `cdab` has the words from the last to the first. A wrong one gives a wrong value that may look right: compare with the display;
  `stationowl read <path> --raw <tag>` shows all of them.
- Several names take consecutive addresses or bits: `HPU/PT1, HPU/PT2 input 100 u16`.
- value = raw × scale + offset.
- **absent** is the raw number with which a device says that it has no value, for example without a sensor;
  several with commas. The tag is `bad` then, and no alarm looks at it. The number stands for what is in the
  registers, before scale and offset: `absent 0x8000` are the bits, whatever the type is, and `absent -32768` is
  the same for an `i16`. In a message it is the number as it is sent: `absent -999`. NaN is never a value.

### Rows of a broker
`IDS topic "TOPIC" [field "PATH"] stale N s [retained] [scale N] [offset N] [absent N]`, below
`source mqtt "host:1883"` or `source mqtt tls "host:8883"`: the device tells its values to an MQTT broker, and stationowl listens there.
```
template WELL
  measure pressure PT range 0..10 bar
  measure current I range 0..60 A
  source mqtt "10.0.3.5:1883"
    PT, I topic "wells/{number}/pump" field "{tag}" stale 60 s
use WELL x 3
```
- Without `field` the payload is the value. With it the payload is JSON, and `field "value.bar"` is the 1.2
  in `{"value": {"bar": 1.2}}`. A state is its number or one of the words after `values`.
- **stale** has to be written. Nobody asks an MQTT device, so only this says after how much silence the
  value on the screen is no longer one. Take two or three times the interval of the device.
- **retained** lets a message count that the broker had stored before; nobody knows how old that is.
  Without it only what comes while stationowl listens is a value.
- In both texts `{unit}` is the name of the unit of the value, `{tag}` its own name and `{number}` the digits at
  the end of the unit's name: `INV07` is 7. So one template holds for all; `step address` does not move topics.
- A payload that is no number, no name, no JSON or lacks the field is `bad`; so is a topic that the broker does
  not let us hear. The others go on. A state with two values also takes `true` and `false`.
- A topic has no `+` or `#`. A user or password never stands in a plant (P1026). They stand in variables of the
  environment of `serve` and `read`, for `10.0.3.5:1883` in `STATIONOWL_MQTT_USER_10_0_3_5_1883` and
  `STATIONOWL_MQTT_PASSWORD_10_0_3_5_1883`.
- **tls**: everything to and from the broker is encrypted, and the broker has to prove who it is before it hears
  a password: its certificate must be valid now, be for the host as it stands in the plant, and come from an
  authority that the computer trusts, or from the one in `serve --authority ca.pem`. None of this can be left
  out. When it fails, the values are `offline` and `serve` writes why. Without `tls` a password goes over the
  network as it is; `serve` says so at its start. One broker is written in one of the two ways (P1027).
- The simulator speaks no TLS. `sim --serve` therefore says `plain:127.0.0.1:5021` for such a broker, which
  `--device` takes for an address of this computer only.
- Commands do not go over MQTT.

## Commands
What a person may ask an equipment to do. `stationowl commands <path>` lists them. The program
`stationowl-command` sends one, and only to the simulator on this computer; a real device is never
written to. No set points: a command only switches.

```
unit HPU
  tank T1
  pump P1, P2 from T1 to Y9
  valve Y9
  measure level LT1 on T1
  state RUN1, RUN2 on P1, P2 values stopped, running, fault
  state OPEN on Y9 values closed, open

command modbus tcp "10.0.0.5:502" station 1
  HPU/P1, HPU/P2 start coil 0
  HPU/P1, HPU/P2 stop coil 2
  HPU/Y9 open holding 100 value 1
  HPU/Y9 close holding 100 value 2

condition HPU/P1, HPU/P2 start needs HPU/LT1 > 15 % "Too little oil in the tank"
```
A row is `IDS COMMAND coil|holding ADDRESS [value N]`; without `value` a 1 is written. Several names
take consecutive addresses.

| Equipment | Commands |
| --- | --- |
| pump, motor, generator, inverter, drive | start, stop, reset |
| valve | open, close |
| breaker | open, close, reset |
| disconnector, earthing-switch, transformer | none: whoever switches them stands before them |

- Every command needs a state on its equipment that shows what became of it, by the names of its
  values (as in "Simulation" below) and from another place than the one that is written (P1022).
- `condition` holds a command back in this program while the comparison is not true. It is not an
  interlock: protection stays in the PLC or the device, which must refuse a wrong command by itself.
- A condition is looked at twice, when a command is selected and when it is confirmed, with values
  read at that moment. No good value, or one outside the range of its measure, holds back too.
- Several conditions on one command must all hold. One on `stop` is told by `review` (R1012).
- In the simulator an equipment that was commanded is in hand: automatic control leaves it alone.
  `reset` clears a fault and gives it back, but starts nothing that was stopped by hand.
- `stationowl serve <plant> --data <data> --simulate` runs a plant that takes commands, and
  `stationowl-command allow <data> <user>` lets one of its users command. From there on:
  - on the page: `stationowl-command serve <plant> --data <data>` beside the server. The faceplate of
    an equipment then has its commands, after the password was typed once more, with the reason
    beside one that is held back.
  - in a terminal: `stationowl-command send <plant> HPU/P1 stop --data <data> --user <user>`.
- Both show the conditions and the state, want a confirmation within 20 s, and say whether the state
  showed the effect within 15 s. After `stationowl apply` the last revision counts; leave `<plant>`
  out.

Every step stands in `commands.log` in the data folder: who, which command, the values at that
moment, why it was held back and what came of it. Nothing is sent that cannot be written down.
`stationowl history <data> --commands` lists it; `--check` finds a line that was changed.

No role brings the permission to command, not even `admin`; it is given to a person and ends when
the user is removed.

## Templates
```
template INV "Inverter" medium power
  inverter U rated 50 kW to grid
  measure power PAC on U range 0..60 kW
  measure temperature TMP on U range -20..90 C
  alarm TMP > 75 C priority high "Inverter hot"
  source modbus tcp "10.0.0.20:502"
    PAC input 0 u16 scale 0.01
    TMP input 1 i16 scale 0.1

unit PV "Field"
  node grid
  use INV x 35 step station 1
  use INV as BIG offset station 50
    set U rated 100 kW
    set PAC range 0..120 kW
    measure temperature TMP2 "Second heat sink" on U range -20..90 C
    source modbus tcp "10.0.0.20:502"
      TMP2 input 2 i16 scale 0.1
  use INV x 5 as WEST step station 1 device "10.0.0.21:502"
  set INV07/TMP/high limit 70 C
```
- `use … as NAME` makes one unit; `use … x 35` makes `INV01` to `INV35`, or `NAME01` … with `as`.
- Names in a template are looked up where it is used, so `grid` above is `PV/grid`.
- **offset** moves the sources and commands of all instances, **step** those of each further one.
- **device** puts another device in place of the one that the template names, in its sources and
  commands. The template must name exactly one.
- What stands below a `use` belongs to these instances only, as if it stood at the end of the
  template: a measure, state, alarm, source or anything else a unit may have. So `offset` and `step`
  move its addresses too: `TMP2` above is read from station 51. A source below `use` on a device that
  the template does not name stays there.
- Nothing can be taken away: what only some instances have belongs below their `use`.
- All `.plant` files of a folder are one plant, so a template may stand in a file of its own.
  `stationowl template` lists models of usual devices, and `stationowl template drive > drive.plant` copies one
  there. Its register addresses are examples and are replaced in the copy.
- **set** changes what is already there, for elements in or below its own unit: a property of
  equipment, the `range` of a measure, the `every` and `soon` of a service, and the `limit`, `priority`, `delay` and `deadband` of an
  alarm. A `set` in an outer unit wins over one further in. Only a `photo` may be new there.

## Photos
`pump P1 photo "p1.jpg"` shows a photo in the faceplate of the equipment, below its values, so that
whoever stands in the plant finds the right pump. It is shown nowhere else.

- The file is a PNG, JPEG or WebP of up to 2 MB in the folder `photos` beside the `.plant` files. Only
  its name is written: letters without accents, digits, `.`, `-` and `_` (P0019).
- A file that is missing or cannot be shown is no mistake of the plant; `review` tells it (R1014).
- The pumps of a template look alike and stand in different places: `set WELL3/P1 photo "well3.jpg"`.

## Simulation
The simulator knows how each kind behaves. These properties tune it; without them it takes
values that suit the medium and the pumps of the same network. It shows how a plant behaves; it
is not a design calculation.

| Property | On | Meaning |
| --- | --- | --- |
| `volume 800 l` | tank, accumulator | full volume |
| `level 60 %` | tank | level at the start |
| `pressure 5 bar` | tank | pressure at its connection, for example from its height |
| `flow 60 l/min` `pressure 150 bar` | pump | rated point: this flow up to this pressure, nothing at 1.2 times it |
| `precharge 90 bar` | accumulator | it takes liquid above this pressure |
| `flow 6 l/min` `drop 120 bar` | valve, filter, cooler, heat-exchanger, meter | passes this flow at this pressure difference |
| `control PT1` `start 130 bar` `stop 160 bar` | pump, valve | runs or opens by itself: from below `start` until `stop`, or from above `start` down to `stop` |
| `mode duty-standby` | pumps | equal pumps in the order in which they are written: the first one without a fault runs; each further one helps when the value goes a quarter of the way from `stop` to `start` beyond `start`, or in place of one with a fault, until that is reset. `mode manual`: it runs from the start and only a hand changes that |
| `normally closed` | valve | closed at the start |
| `normally open` | breaker, disconnector | open at the start, for example a coupler |
| `cooling 10 kW` | cooler | heat it takes out at 30 K above the surroundings |
| `temperature 35 C` | tank | temperature at the start |
| `rated 50 kW` `voltage 400 V` | pump, motor, inverter, generator, drive, transformer, meter, generic; `voltage` also breaker, disconnector | electrical values; `review` compares the range of a power measure with them (R1013) |
| `secondary 400 V` | transformer | voltage of its outgoing side, which its measures belong to; `voltage` is the incoming one, `rated` is in kVA |
| `power-factor 0.9` | pump, motor, inverter, generator, drive, generic | real by apparent power (cos φ), above 0 and at most 1 (P0020); 1 without it. Reactive power adds up along the connections as real power does |

- Any other word with a value is kept as information. `review` tells when it is a number (R1011),
  because it looks as if it did something.
- Connections have no resistance: what they join has one pressure.
- A pump, valve, filter, cooler or meter without `from` or without `to` leads out of the plant, where the
  pressure is 0. So water comes in through a pump without `from`, or from a tank with a `pressure`
  through a valve: `tank SEWER pressure 1 bar`, `valve VI flow 40 m3/h drop 1 bar from SEWER to T1`.
- A tank that nothing in the plant fills keeps its level; a full tank runs over.
- A measure `on` a pump, valve or meter reads the pressure behind it, on a filter before it.
- Automatic control stands for the plant's own controller; stationowl does not control anything.
- Inverters give `rated` at 1000 W/m2; the irradiance measures of the plant say how much sun
  there is. Without a closed way to the grid (an element that feeds nothing further) they wait.
- **Electrical networks with loads.** A motor, pump or drive, and a `generic` or `meter` with `rated`, at the end of a
  cable takes power: 80 % of `rated`, a pump what it lifts, one without `rated` nothing. The supply is
  what has no `from` (an intake `breaker`, `meter`, `generic` or `node`), and if there is none, what feeds nothing
  further. It gives what the others need, or takes back what inverters have left: less than 0 at a supply
  that feeds, more than 0 at one that is fed. Without a load in it a network is as in the line above.
- Power goes against the arrow too, as through a coupler (`breaker QC normally open from BL1 to BL2`). Transformers
  side by side share by `rated`. They lose 0.2 % of `rated` and 1 % more at full load, a drive 3 %.
- Behind an open breaker, disconnector or drive, and where an earthing switch is closed, nothing has voltage:
  motors and pumps stand, inverters and generators wait, `voltage` is 0. An open switch shows the voltage of
  the side that has it. There are no short circuits, voltage drops or protection in this.
- Voltages that are written count for everything up to the next transformer.
- Several current measures on an inverter share its current, as strings do; on any other equipment each is a phase.
- A state follows its equipment by the names of its values:

| Equipment | Values it knows |
| --- | --- |
| pump, motor, generator, inverter, drive | running/on, stopped/off/ready, standby (inverter without grid or sun), fault/tripped/failed |
| valve | open/on, closed/off |
| breaker | closed/on, open/off; after a trip tripped, without that word open/off, without these fault |
| disconnector | closed/on, open/off |
| earthing-switch | earthed/closed/on, open/off; open at the start |
| filter | clean/normal/ok/off, clogged/dirty/fault/on |
| cylinder | extended/applied/out/on, retracted/released/in/off |

- A relay often tells the position of a switch in two bits: `values moving, open, closed, invalid`. Any other
  word than those above says that the position is not known; a disconnector and an earthing switch are then
  drawn dashed, between open and closed, as they are without a good value.
- stationowl shows positions. Locks between switches belong into the switchgear, and nothing on a screen
  proves that a part has no voltage.
- What nothing moves (surroundings, a speed or frequency without a machine) rests in the middle
  of its range; a state rests at its first value.

## Live and dead lines
On a screen every line and busbar that carries power shows what the positions and measures say. `render <path> --text
--at 60` prints the same as words.

| Word | Drawn | When |
| --- | --- | --- |
| live | solid and thick | something proves a voltage: a measure of voltage, power or current above 0.5 % of its range, a machine that runs; or a closed way leads to the supply |
| dead | thin, dashed | every way to what could feed it is known to be open, or its voltage is measured to be 0 |
| earthed | dash and dot, with the sign of earth | dead, and a closed earthing switch is connected to it, not through a transformer |
| unknown | dots and a question mark | neither can be said |

- The supply is what has no `from`, or where there is none, what feeds nothing further; it counts as live until a
  measure says otherwise. Inverters and generators feed while they run.
- A position without a good value, one that is `moving` or `fault`, a switch without a position in the plant, and two
  that contradict each other are unknown, and so is what could get a voltage through them; never dead.
- Behind a drive or inverter that stands still it is unknown while the other side is live: electronics are no gap.
- A measure counts more than positions; of two measures the one that has seen a voltage.
- What is earthed and has a closed way to the supply is unknown: one of both is told wrongly.
- An earthing switch `on` a breaker or disconnector is on its outgoing side, as it is drawn.
- **It is a picture and no proof that something is dead: test before touching.** Nothing is locked or released by it.

## Scenarios
A `.scenario` file says what happens to a plant in a run and what must follow.
`stationowl sim <plant> --scenario <file>` runs it and fails when an expectation is not met.

```scenario
scenario "Main pump fault"
at 300 s trip HPU/P1
at 301 s expect HPU/RUN1 == fault
from 300 s to 600 s reach HPU/RUN2 == running
from 240 s to 900 s expect HPU/PT1 > 120 bar
at 900 s set HPU/LT1 12 %
run 1500 s
```

| Line | Meaning |
| --- | --- |
| `scenario "label"` | its name |
| `at T s start\|stop IDS` | pump, motor, generator, inverter, drive |
| `at T s open\|close IDS` | valve, breaker, disconnector, earthing-switch |
| `at T s trip\|reset IDS` | a fault and its end; a tripped filter is clogged |
| `at T s auto IDS` | gives equipment that was commanded by hand back to automatic control |
| `at T s set IDS VALUE` | holds a measure or state, like a stuck sensor; an irradiance is also the sun |
| `at T s release IDS` | ends `set` |
| `at T s expect IDS OP VALUE` | must hold at that time |
| `from T s to T s expect IDS OP VALUE` | must hold all the time |
| `from T s to T s reach IDS OP VALUE` | must hold at least once |
| `run T s` | how long; without it until the last time in the file |

With `--serve` the run follows the clock and every device of the plant answers on a local Modbus
TCP port, for reading only.

Ids are always full. At one time expectations are read first, then events happen. `==` compares
a measure as it is shown, to the last digit.
