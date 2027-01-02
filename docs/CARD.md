# stationowl language card

A plant is text in `.plant` files. Screens, lists, alarms and a simulator are derived from it.
Write what there is and what it is connected to; never positions, colours or tag lists.

```plant
plant "Water supply"

unit PUMPS "Pump house" medium water
  node header "Pressure header"
  tank T1 "Raw water tank" volume 40 m3 level 60 %
  pump P1, P2 "Main pump" flow 30 m3/h pressure 6 bar from T1 to header mode duty-standby control PT1 start 4 bar stop 6 bar
  valve V1 "Outlet valve" flow 25 m3/h drop 5 bar from header to NET/F1
  measure pressure PT1 "Header pressure" on header range 0..10 bar
  measure level LT1 "Raw water level" on T1
  state RUN1, RUN2 "Main pump" on P1, P2 values stopped, running, fault
  alarm PT1 < 3 bar priority high delay 60 s deadband 0.2 bar "Header pressure low"
  alarm LT1 < 20 % delay 10 s "Raw water level low"
  alarm LT1 < 10 % priority urgent name low_low delay 10 s "Raw water level very low"
  alarm RUN1, RUN2 == fault priority high "Main pump fault"

unit NET "Supply" medium water
  filter F1 "Filter" to M1
  meter M1 "Supply meter"
  measure flow FT1 "Supply" on M1 range 0..60 m3/h

template FAN "Fan" medium air
  motor M "Fan motor" rated 2 kW to duct
  measure current I "Motor current" on M range 0..10 A
  source modbus tcp "10.0.0.20:502"
    I input 0 u16 scale 0.01

unit AIR "Ventilation" medium air
  node duct "Air duct"
  use FAN x 3 as F step station 1
    set I range 0..20 A

source modbus tcp "10.0.0.5:502" station 1
  PUMPS/PT1, PUMPS/LT1 input 0 i16 scale 0.01
  NET/FT1 input 2 u16 scale 0.01
  PUMPS/RUN1, PUMPS/RUN2 holding 10 u16

command modbus tcp "10.0.0.5:502" station 1
  PUMPS/P1, PUMPS/P2 start coil 0
  PUMPS/P1, PUMPS/P2 stop coil 2
condition PUMPS/P1, PUMPS/P2 start needs PUMPS/LT1 > 15 % "Too little water in the tank"
```

## Rules of writing
- One statement per line; two spaces deeper = belongs to the line above. `#` begins a comment.
- Names: a letter, then letters, digits, `_`; English letters. Lists `P1, P2`, ranges `A1..A4`.
- An id is the path: `PUMPS/PT1`. Inside its own unit the name alone is enough, from elsewhere the path.
- Labels and alarm texts stand in quotes; a translation follows its text: `"Pump" tr "Pompa"`.
- Numbers: `0.5`, then a space, then the unit. Clauses after the names come in any order.

## Statements
| Statement | Notes |
| --- | --- |
| `plant "label"` | once, at the top |
| `unit NAME "label" [medium M] [screen own\|inline]` | units may stand in units; each gets a screen |
| `node NAMES "label"` | a junction, header or busbar |
| `KIND NAMES "label" [from IDS] [to IDS] [on IDS] [medium M] [property]…` | from/to = flow direction; `on` hangs on it |
| `connect IDS to IDS [medium M]` | a pipe or cable without equipment |
| `measure QUANTITY NAMES "label" on IDS range LOW..HIGH UNIT` | `%` has the range 0..100; `given` at the end of an energy: what goes against the arrows |
| `time utc +01:00 [summer eu]` | at the top: local time in winter; for shifts and tariffs |
| `shift\|tariff NAME "label" 22:00..06:00 mon..fri` | at the top; past midnight it belongs to the day it began; a second line with the name adds hours |
| `report NAME "label" each day\|month [of UNITS] [values MEASURES]` | at the top; the server writes it: energy, alarms, hours and starts of machines, outages; of `values` also lowest, mean, highest |
| `state NAMES "label" on IDS values NAMES` | values count from 0; without them `off, on` |
| `alarm IDS OP LIMIT "text" [priority P] [delay N s] [deadband N UNIT] [name NAME]` | id: `PT1/low`, `PT1/high`, `RUN1/fault`; a second one in the same direction needs `name` |
| `service NAME "what to do" on IDS every N h or N starts or N months [soon 10 %]` | maintenance, 1 to 3 limits; also `closings` of a breaker, `days` `weeks` `years`; hours and starts come from a measure of hours or a state on it; a filter: `every 4000 h of P1`; id `P1/NAME`; `set P1/NAME every 500 h` |
| `template NAME "label" [medium M]` | the lines of a unit, once; must be used |
| `use TEMPLATE [x COUNT] [as NAME] [offset\|step station\|address N] [device "host:port"]` | `x 3 as F` makes F1, F2, F3 and `x 35` makes `INV01`…; `device` replaces the template's; lines below it (`set`, `measure`, `alarm`, `source`…) are only for these instances, as if at the end of the template, moved by offset and step too; names in a template are looked up where it is used |
| `set IDS CHANGE` | changes a property, `range`, `limit`, `priority`, `delay`, `deadband`: `set PT1/low limit 3 bar` |
| `source modbus tcp\|rtu "host:port" [station N]` | its rows: `IDS AREA ADDRESS [TYPE or bit N] [order O] [scale N] [offset N] [absent N]`; `absent 0x8000`: the raw number that means "no value" (8000h in a manual) |
| `source mqtt [tls] "host:port"` | its rows: `IDS topic "a/b" [field "x.y"] stale N s [retained] [scale N] [offset N] [absent N]`; `field` in JSON; `{unit}`, `{tag}`, `{number}` (INV07: 7) in both texts; `stale`: silence after which it is old; `retained`: a stored message counts too |
| `command modbus tcp\|rtu "host:port" [station N]` | what may be switched; its rows: `IDS COMMAND coil\|holding ADDRESS [value N]`; `stationowl-command` sends it to the simulator only |
| `condition IDS COMMANDS needs ID OP LIMIT "reason"` | holds a command back here; never an interlock |
| `allow RULE [on IDS] "reason"` | a finding of `review` that is meant to be so |

- KIND: tank pump valve motor accumulator cylinder filter cooler heat-exchanger generator breaker
  inverter transformer disconnector earthing-switch drive meter generic
- MEDIUM M: oil water air power signal. PRIORITY P: low medium high urgent (medium without it)
- QUANTITY and units: pressure `bar`; level `%`; temperature `C`; flow `l/min` `m3/h`; speed `rpm`;
  power `kW` `MW`; apparent-power `kVA` `MVA`; reactive-power `kvar` `Mvar`; power-factor `pf`;
  distortion `%` (THD); voltage `V` `kV`; current `A` `kA`; frequency `Hz`; position `%` `mm`; hours `h`;
  energy `kWh` `MWh`; reactive-energy `kvarh` `Mvarh`; irradiance `W/m2`
- OP: `<` `<=` `>` `>=` for measures, `==` `!=` with a value for states.
- AREA: input holding (registers), coil discrete (bits: write no TYPE, not even `bool`). TYPE: u16 i16 u32 i32 f32 u64 i64 f64.
  ADDRESS counts from 0; several ids take the next addresses by themselves (32 bits take two, 64 bits four).
- O, only for those: `abcd` high word first (without `order`), `cdab` low word first, `badc` `dcba` bytes swapped too.
- COMMAND: start stop reset (pump, motor, generator, inverter), open close (valve), open close reset
  (breaker). A state on the equipment must show the effect (P1022). Keep `stop` free of conditions.
- Hints for the drawing, rarely needed: `place left|right|top|bottom`, `order N`.

## Properties the simulator knows
`volume 800 l` `level 60 %` `temperature 35 C` `pressure 1 bar` tank · `volume` `precharge 90 bar` accumulator ·
`flow 60 l/min` `pressure 150 bar` pump · `flow` `drop 5 bar` valve, filter, cooler, meter ·
`control PT1` `start` `stop` pump, valve (by itself: from below `start` until `stop`, or above) ·
`mode duty-standby|manual` pumps · `normally closed` valve · `normally open` breaker, disconnector · `cooling 10 kW` cooler ·
`rated 50 kW` `voltage 400 V` `power-factor 0.9` electrical ·
`rated 1000 kVA` `voltage 20 kV` `secondary 400 V` transformer. Any other `word value` is information (a number: R1011).
`photo "p1.jpg"` on any equipment: a PNG, JPEG or WebP in the folder `photos` beside the plant, for its faceplate.
Water comes into the plant through a pump without `from`, or from a tank with `pressure` through a
valve; outside is 0 bar. A fan is a `motor` to a node.
Electrical: what has no `from` (breaker, meter, generic) is the supply; motors, pumps, drives and
`generic L rated 30 kW` at the end of a cable take power. A line for each feeder: `breaker Q1 from BB to M1`.
`stationowl template` has models of usual devices (energy meter, feeder relay, transformer monitor, drive): copy one
into a file beside the plant, write the registers of the real device into it, `use` it.
State values it recognises: stopped running fault; closed open; closed open tripped (breaker);
open earthed (earthing-switch); clean clogged; off standby running fault (inverter); released applied.

## Mistakes that happen most
- `120bar` → `120 bar`; `on P1..P3` with two names: one owner for all or one for each.
- A pump or filter that feeds the next one: name it once, `from T1 to F1`, not also in F1.
- Every measure and state needs a source row, or `check` warns (P1010); two tags on one address: P1011.
- The limit has to lie inside the range; no alarm limit at its very end (R1007).
- The range of a power has to reach the `rated` of what feeds it, together where all goes through one meter (R1013).
- An alarm on a measure without `deadband` or `delay` may chatter (R1006).
- Pressures, temperatures and levels want an alarm, or `allow R1004 on TT1 "why not"`.
- At most one fifth of the alarms urgent, so that urgent keeps its meaning (R1010).

## Requirements (`.req`) and scenarios (`.scenario`) beside the plant
```requirement
requirement W1 "One pump is enough when the other fails" source "Spec 2.1"
  at 300 s trip PUMPS/P1
  from 300 s to 303 s raise PUMPS/RUN1/fault
  from 360 s to 900 s expect PUMPS/PT1 > 3 bar
  alarm PUMPS/LT1 < 20 % priority medium
  screen PUMPS shows PUMPS/PT1, PUMPS/LT1
  condition PUMPS/P1 start needs PUMPS/LT1 > 10 %
```

```scenario
scenario "Outlet closed by hand"
at 100 s close PUMPS/V1
from 200 s to 300 s reach NET/FT1 < 1 m3/h
at 300 s open PUMPS/V1
at 320 s set PUMPS/LT1 5 %
at 340 s expect PUMPS/LT1 < 10 %
at 350 s release PUMPS/LT1
run 400 s
```
Events: start stop (pump, motor, generator, inverter, drive), open close (valve, breaker, disconnector,
earthing-switch), trip reset,
auto, set release (a value, like a stuck sensor). expect = all the time, reach = at least once.
Ids are always whole paths. Each requirement begins with the plant at rest.

## Way of working
Write → `check` until ok without warnings → `review` → `verify` → look at the screen as text →
`plan` old new before anybody changes a running plant. `explain CODE` tells more about a finding.
