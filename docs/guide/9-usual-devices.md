# Usual electrical devices

An energy meter, a relay, the monitor of a transformer and a drive are much the same everywhere. Models of
them come with the program:

```console
$ stationowl template
…
```

They are copied beside the plant, one file for each kind of device:

```console
$ mkdir hall
$ stationowl template feeder-relay > hall/feeder-relay.plant
$ stationowl template drive > hall/drive.plant
```

The copy is yours. **Its register addresses are examples of our own and fit no product**: write those of your
device into the rows below `source`, once for all devices that are alike. What each value means and what goes wrong
most is in the manual of the template:

```console
$ stationowl template feeder-relay --manual
…
```

## One line for each device

All files of a folder are one plant. A template is used with its name, the address of the device, and what it is
connected to:

```plant hall/plant.plant
plant "Hall"

unit H "Hall" medium power
  breaker Q0 "Intake" voltage 400 V to BB
  node BB "Busbar"
  use FEEDER as F1 device "192.168.1.61:502"
    connect BB to Q
  use FEEDER as F2 device "192.168.1.62:502"
    connect BB to Q
    set I1, I2, I3 range 0..400 A
  use DRIVE as D1 device "192.168.1.71:502"
    connect F1/Q to D
  motor M1 "Fan" rated 30 kW from D1/D
  motor M2 "Pump" rated 75 kW power-factor 0.85 from F2/Q
  state Q0POS "Position" on Q0 values open, closed

source modbus tcp "192.168.1.60:502"
  H/Q0POS discrete 0
```

Where many devices hang on one gateway, `use FEEDER x 8 as F step station 1` writes eight of them.

```console
$ stationowl check hall
ok: 4 units, 6 equipment, 20 tags, 6 alarms, 0 warnings
$ stationowl review hall
review: 0 findings
```

## Try it without the devices

```console
$ stationowl sim hall --for 20 --every 20 --tags H/F1/POS,H/F1/I1,H/F1/P,H/D1/RUN,H/D1/P
time_s  H/F1/POS  H/F1/I1  H/F1/P  H/D1/RUN  H/D1/P
0       closed    0.0      0.0     running   0.00
20      closed    37.6     24.7    running   24.72

ok: 20 s simulated, 0 events, 0 expectations met
```

The drive takes a little more than its motor gives, and the feeder shows it. On the screen of the hall the lines say
what has a voltage; what they mean stands below it. **That is a picture and no proof that something is dead.**

With the real device go on as [with every first device](8-first-device.md): read once, compare each value with the
display, and only then watch. The order of the words, the ratio of current transformers and the words of a position
are wrong more often than right at the first try.
