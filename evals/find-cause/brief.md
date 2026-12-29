# What happened that night?

`plant.plant` is a plant for process water. Last night something went wrong. The states of the pumps
were not recorded; `night.csv` has the six measured values, every 10 s from the start of the plant.
We know that the simulator shows this plant very well and that no more than five things happened,
at any second: equipment failed or was switched by hand, or a transmitter stood still.

Find out what happened. Write it as a scenario into `night.scenario`, so that

    stationowl sim plant.plant --scenario night.scenario --tags PW/LT1,PW/PT1,PW/PT2,PW/FT1,PW/FT2,PW/FT3 --every 10 --csv

gives the same values as `night.csv` (a few rows may differ a little). At most five events, no more
than needed. The plant itself stays as it is.
