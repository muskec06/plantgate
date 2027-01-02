# A switchboard with two supplies

Two transformers, two busbars and a coupler between them: when one transformer is lost, the other one feeds
everything. This page writes such a board, sees which lines carry power, and tests the loss. The
[usual devices](9-usual-devices.md) come from their templates.

```console
$ mkdir board
$ stationowl template feeder-relay > board/feeder-relay.plant
$ stationowl template transformer-monitor > board/transformer-monitor.plant
```

```plant board/plant.plant
plant "Board"

unit B "Main board" medium power
  node B1, B2 "Busbar"
  use TRANSFORMER x 2 as T step station 1 device "192.168.1.80:502"
  use FEEDER x 2 as IN "Incomer" step station 1 device "192.168.1.81:502"
    set I1..I3 range 0..1600 A
    set P range -1000..1000 kW
  connect T1/T to IN1/Q
  connect T2/T to IN2/Q
  connect IN1/Q to B1
  connect IN2/Q to B2
  breaker QC "Coupler" normally open from B1 to B2
  generic L1 "Workshop" rated 300 kW power-factor 0.9 from B1
  generic L2 "Offices" rated 200 kW power-factor 0.95 from B2
  state CQ "Coupler" on QC values open, closed

source modbus tcp "192.168.1.82:502"
  B/CQ discrete 0
```

- What has no `from` is the supply: here the two transformers.
- `normally open` is the position of the coupler when nothing has happened.
- Each breaker has a state for its position. Without one nobody knows what has a voltage behind it, and the screen
  says so.

```console
$ stationowl check board
ok: 5 units, 7 equipment, 19 tags, 14 alarms, 0 warnings
$ stationowl review board
review: 0 findings
```

## What carries power

On a screen a line that carries power is solid, one without is thin and dashed, and where nothing proves it there are
dots and a question mark. The same in words, after a minute of simulation:

```console
$ stationowl render board --text --at 60 | grep -E "^(live|dead|earth|unknown)"
live B/B1
live B/B2
live B/T1/T -> B/IN1/Q
live B/T2/T -> B/IN2/Q
live B/IN1/Q -> B/B1
live B/IN2/Q -> B/B2
live B/B1 -> B/QC
live B/QC -> B/B2
live B/B1 -> B/L1
live B/B2 -> B/L2
```

**It is a picture and no proof that something is dead: test before touching.** An `earthing-switch` is drawn with the sign
of earth, and what hangs on it as earthed. stationowl gives no command to it, nor to a disconnector or a transformer.

## When a transformer is lost

`board/plant.req` says what must hold:

```requirement board/plant.req
requirement B1 "One transformer feeds both busbars" source "Concept 1"
  at 300 s trip B/IN1/Q
  from 300 s to 302 s raise B/IN1/TRIP/tripped
  at 320 s close B/QC
  from 360 s to 3600 s expect B/IN2/P > 380 kW
  from 360 s to 3600 s expect B/T2/TW < 105 C
```

```console
$ stationowl verify board
met     B1 One transformer feeds both busbars
verify: 1 of 1 requirement met
```

The incomer is open before the coupler closes, or the lost transformer would get its voltage from behind. Who may close
the coupler, and when, is the work of the interlock in the switchgear; stationowl shows and tests, it does not replace it.

The simulator adds up what the loads take and follows the positions of the breakers. It does not calculate short
circuits, voltage drops or protection. A whole factory with four shops and 15 feeders is the example `factory-supply`.

## Who takes how much energy

A server with a data folder adds up every energy meter, and every power where no meter counts, in quarters of an hour.
Write the local time and, if you like, shifts and tariffs at the top of the plant:

```plant board/time.plant
time utc +01:00 summer eu
shift DAY "Day" 06:00..18:00 mon..fri
tariff LOW "Low" 22:00..06:00
tariff HIGH "High" 06:00..22:00
```

End a server that still runs from another page, then:

```console
$ stationowl check board
ok: 5 units, 7 equipment, 19 tags, 14 alarms, 0 warnings
$ stationowl serve board --simulate --speed 100 --data board-data &
http://127.0.0.1:8420 (19 tags, simulated)
$ sleep 5
$ stationowl energy board --data board-data --by tariff
…
```

Each line of the answer hangs on the one above it: an incomer stands before its feeders, so nothing is added up twice, and
`(not measured)` is what went into a busbar and came out at no meter. What the server did not see is told and never made
up. `--by day,shift` divides further, `--csv` is for a spreadsheet. It is no meter for billing.

On the page the same stands under **Energy**: a day, a week, a month or a year as bars of one meter, divided by shift or
tariff, and below it every meter with what hangs on what. A hatched place says that not all of this time was seen, so a
small bar there is no proof of little use. The address holds what is shown and can be sent to somebody else.
