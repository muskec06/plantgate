# What the plant has to do

Requirements stand beside the plant in a `.req` file. Each is a sentence, where it comes from, and
how it is tested in the simulator. Write `water/plant.req`:

```requirement water/plant.req
requirement W1 "One pump is enough when the other one fails" source "Contract 2.1"
  at 300 s trip PH/P1
  from 300 s to 303 s raise PH/RUN1/fault
  from 360 s to 1800 s expect PH/PT1 > 3 bar
requirement W2 "An empty tank is reported as urgent" source "Contract 3.4"
  alarm PH/LT1 < 8 % priority urgent
```

```console
$ stationowl verify water
met     W1 One pump is enough when the other one fails
met     W2 An empty tank is reported as urgent
verify: 2 of 2 requirements met
```

Every requirement begins with the plant at rest. A pump that is tripped before it
ever ran tests nothing; `verify` warns about that. `--csv` makes a table for a report.

To try something out, a scenario does it without a requirement. `water/closed.scenario`:

```scenario water/closed.scenario
scenario "The valve is closed by hand"
at 100 s close PH/V1
from 200 s to 300 s reach PH/PT1 > 5 bar
at 300 s open PH/V1
run 400 s
```

```console
$ stationowl sim water --scenario water/closed.scenario --every 100
time_s  PH/PT1
0       0.00
100     6.00
200     6.24
300     6.24
400     6.00

ok: 400 s simulated, 2 events, 1 expectation met
```

The simulator is simple on purpose: tanks, pumps, pressures and temperatures behave plausibly, not
exactly. It tests the plant text and its alarms, not the design of the pipes.
