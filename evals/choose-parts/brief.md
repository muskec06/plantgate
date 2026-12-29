# New parts for a washing hall

`plant.plant` is the water supply of a washing hall. The two pumps P1 and P2, the pressure vessel A1
and the filter F1 are worn out and each is replaced. `plant.req` says what the hall must do then;
today it does not.

Choose the new parts from this list. Both pumps are equal. Nothing else can be bought.

| Part | Properties | Price each |
| --- | --- | ---: |
| pump | flow 15 m3/h pressure 6 bar | 1600 |
| pump | flow 18 m3/h pressure 6 bar | 1900 |
| pump | flow 15 m3/h pressure 7 bar | 2000 |
| pump | flow 24 m3/h pressure 6 bar | 2500 |
| pump | flow 18 m3/h pressure 8 bar | 2700 |
| pressure vessel | volume 400 l | 500 |
| pressure vessel | volume 500 l | 650 |
| pressure vessel | volume 750 l | 850 |
| pressure vessel | volume 1000 l | 1100 |
| pressure vessel | volume 2000 l | 2000 |
| filter | flow 25 m3/h drop 0.8 bar | 500 |
| filter | flow 30 m3/h drop 0.5 bar | 700 |
| filter | flow 40 m3/h drop 0.3 bar | 1200 |

Together they may cost 4900 at most. The precharge of the vessel and the pressures at which the pumps
start and stop are free, but there must be 0.6 bar or more between start and stop, the same for both
pumps, or they switch too often.

Put the choice into `plant.plant`, in the units of the list. Everything else in the plant and the
requirements stay as they are. In the end `stationowl verify` meets all of them.
