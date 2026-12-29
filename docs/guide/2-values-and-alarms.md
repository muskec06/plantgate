# Values and alarms

A **source** says at which address of which device a value is. An **alarm** says when somebody has
to do something. Add these lines at the end of `water/plant.plant`. The alarms are indented,
because they still belong to the unit `PH`; the source stands at the margin:

```plant +water/plant.plant
  alarm PT1 < 3 bar priority high delay 60 s deadband 0.2 bar "Header pressure low"
  alarm LT1 < 20 % delay 10 s deadband 2 % "Raw water level low"
  alarm LT1 < 10 % priority urgent name low_low delay 10 s deadband 2 % "Raw water level very low"
  alarm RUN1, RUN2 == fault priority high "Pump fault"

source modbus tcp "10.0.0.5:502" station 1
  PH/PT1, PH/LT1 input 0 i16 scale 0.01
  PH/RUN1, PH/RUN2 holding 10 u16
```

Addresses count from 0. Two values in one row take two addresses that follow each other.

```console
$ stationowl check water
ok: 1 unit, 4 equipment, 4 tags, 5 alarms, 0 warnings
$ stationowl tags water
tag      type      unit  range                  owner      label            source
PH/PT1   pressure  bar   0..10                  PH/header  Header pressure  modbus tcp 10.0.0.5:502/1 input 0 i16
PH/LT1   level     %     0..100                 PH/T1      Raw water level  modbus tcp 10.0.0.5:502/1 input 1 i16
PH/RUN1  state           stopped|running|fault  PH/P1      Pump             modbus tcp 10.0.0.5:502/1 holding 10 u16
PH/RUN2  state           stopped|running|fault  PH/P2      Pump             modbus tcp 10.0.0.5:502/1 holding 11 u16
$ stationowl alarms water
alarm           priority  condition  delay_s  deadband  text
PH/PT1/low      high      < 3 bar    60       0.2       Header pressure low
PH/LT1/low      medium    < 20 %     10       2         Raw water level low
PH/LT1/low_low  urgent    < 10 %     10       2         Raw water level very low
PH/RUN1/fault   high      == fault                      Pump fault
PH/RUN2/fault   high      == fault                      Pump fault
```

Both lists come out of the text, with `--csv` for a spreadsheet. Nothing is kept in a second place.

`check` finds what is wrong; `review` finds what is unwise, such as alarms that chatter or too many
urgent ones:

```console
$ stationowl review water
review: 0 findings
```

A finding that is meant to be so gets a line with a reason in the plant: `allow R1004 on PT1 "…"`.

## See it live

Start the server and open <http://127.0.0.1:8420> in a browser. The built-in simulator answers in
place of the device. It ends with Ctrl+C. The `&` lets the terminal go on; then `kill %1` ends it.
Only one server can have the port, another one takes `--port 8421`.

```console
$ stationowl serve water --simulate &
http://127.0.0.1:8420 (4 tags, simulated)
```

## Several of the same

A **template** is written once and used as often as it is needed. This is only to read, the next
pages go on without it:

```plant
template WELL "Well" medium water
  pump P "Well pump" flow 10 m3/h pressure 3 bar to raw
  state RUN "Well pump" on P values stopped, running, fault
  source modbus tcp "10.0.0.20:502"
    RUN holding 0 u16

unit WELLS "Wells" medium water
  node raw "Raw water line"
  use WELL x 4 as W step station 1
```

That makes `WELLS/W1` to `WELLS/W4`, each with a station of its own. The whole language is in the
[reference](../LANGUAGE.md), and on [one page](../CARD.md).
