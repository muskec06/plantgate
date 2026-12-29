# A first plant

stationowl turns a plant that is written as text into screens, lists, alarms, a simulator and a
server that watches it. The program is one file: unpack the package and put its folder on the
`PATH`, or see [Installing](7-install.md).

Here is a small one: a tank, two pumps and a line to a village. Write it
into `water/plant.plant`:

```plant water/plant.plant
plant "Village water"

unit PH "Pump house" medium water
  node header "Pressure header"
  tank T1 "Raw water tank" volume 40 m3 level 60 %
  pump P1, P2 "Pump" flow 30 m3/h pressure 6 bar from T1 to header mode duty-standby control PT1 start 4 bar stop 6 bar
  valve V1 "Valve to the village" flow 25 m3/h drop 5 bar from header
  measure pressure PT1 "Header pressure" on header range 0..10 bar
  measure level LT1 "Raw water level" on T1
  state RUN1, RUN2 "Pump" on P1, P2 values stopped, running, fault
```

Two spaces deeper means: belongs to the line above. Every line says what there is, and what it is connected to. Nobody says where something is drawn.

```console
$ stationowl check water
ok: 1 unit, 4 equipment, 4 tags, 0 alarms, 0 warnings
```

A mistake would be told with its line and a code, and each code has an explanation:

```console
$ stationowl explain P1010
P1010 value without a source
Other values of the plant are read from a device but this one is not, so it would stay
empty. Add a source row for it.
```

The simulator needs nothing more. After five minutes:

```console
$ stationowl sim water --for 300 --every 60
time_s  PH/PT1  PH/LT1  PH/RUN1  PH/RUN2
0       0.00    60.0    stopped  stopped
60      6.00    60.0    running  stopped
120     6.00    60.0    running  stopped
180     6.00    60.0    running  stopped
240     6.00    60.0    running  stopped
300     6.00    60.0    running  stopped

ok: 300 s simulated, 0 events, 0 expectations met
```

And the screens are there as well:

```console
$ stationowl render water --out screens --at 300
ok: 1 screen in screens
```

![The pump house, drawn from the text above](screens/PH.svg)

To see it live, the plant has to say where its values come from. That is the
[next page](2-values-and-alarms.md).
