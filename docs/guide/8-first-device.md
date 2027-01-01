# The first real device

stationowl only reads. Still, ask whoever is responsible for the device first: some allow one
connection at a time, and the control system may need it. Begin with one device and few values.

## What to look up

In the manual of the device, in the list of its registers:

- the address and port, and the station number (also "unit" or "slave"); a serial device needs a
  gateway to Modbus TCP;
- the area: "input registers" (function 4) are `input`, "holding registers" (function 3) `holding`;
- the number of each register, and **how the manual counts**. stationowl counts from 0, as on the
  wire. A manual that begins with 1 is one too high, and 40101 is mostly `holding 100`;
- whether a number means "no value", such as 8000h without a sensor: `absent 0x8000`;
- type, length, scale and unit: "UINT32, 0.1 kWh" is `u32 scale 0.1`;
- the order of the words: "low word first", "word swap" or CDAB is `order cdab`.

Choose values that somebody can compare: a temperature or a voltage on the display of the device.

## The plant as the manual says it

```plant meter.plant
plant "First device"

unit M "Meter" medium power
  meter E1 "Energy meter"
  measure power P on E1 range 0..500 kW
  measure frequency F on E1 range 45..55 Hz
  measure energy E on E1 range 0..100000000 kWh

source modbus tcp "192.168.1.50:502" station 1
  M/P input 0 f32
  M/F input 2 u16 scale 0.01
  M/E input 4 u64 scale 0.001
```

`check` warns that nothing connects to the meter (P1006). For a first reading that does not matter.

So that this page can be tried without a device, the simulator plays one. It is a meter that sends
the low word first, which our plant does not know:

```console
$ sed 's/f32/f32 order cdab/' meter.plant > real.txt
$ mkdir real && mv real.txt real/meter.plant
$ stationowl sim real --serve --port-base 15020 &
modbus tcp 192.168.1.50:502 is at 127.0.0.1:15020 (3 values, 1 station)
```

With a real device leave `--device` out in what follows.

## Read once and compare

```console
$ stationowl read meter.plant --device 192.168.1.50:502=127.0.0.1:15020
tag  value  unit  quality
M/P  0.0    kW    good
M/F  50.00  Hz    good
M/E  0.0    kWh   good
3 of 3 values good
```

Everything is `good`: the device answered. That does not mean that the numbers are right. The
frequency is what the display says, the power is not. `--raw` shows one value in every way in which
it could be meant:

```console
$ stationowl read meter.plant --raw M/P --device 192.168.1.50:502=127.0.0.1:15020
M/P: modbus tcp 192.168.1.50:502 station 1, input 0 f32
registers 0000 437A
order  u32         i32         f32
abcd   17274       17274       [2.421e-41]
cdab   1132068864  1132068864  250
badc   31299       31299       4.386e-41
dcba   2051211264  2051211264  2.531e35
[ ] is as written; scale 1 offset 0, in kW
in the range 0..500: f32 cdab
```

Here a value has all its digits; a list shows as many as the range of the measure deserves.

The last line names what is in the range of the measure; the display decides between them. Here it is
`f32 cdab`. Correct the plant and compare again:

```console
$ sed -i 's/f32/f32 order cdab/' meter.plant
$ stationowl read meter.plant --device 192.168.1.50:502=127.0.0.1:15020
tag  value  unit  quality
M/P  250.0  kW    good
M/F  50.00  Hz    good
M/E  0.0    kWh   good
3 of 3 values good
```

One comparison is not enough: look again when the value has changed, and at a time when it is not 0.

## What the manual says about requests

stationowl asks for neighbouring registers together, and for a small hole between them too. If the device
refuses that, or a request that is too long for it, the request is divided until it works, and stays so. A device that says "busy"
(exception 06) is asked again, and one that closes the connection is called again. A device that says
nothing at all to a long request looks as if it were `offline`; `--raw` with a single value shows that.

## Numbers that mean "no value"

Many devices send a certain number when they have nothing to say: 8000h without a sensor, FFFFh, or -999.
Only the manual knows it. Until the plant says it too, 8000h with `scale 0.1` is a temperature of -3276.8 and
`good`. `absent 0x8000` in the row makes it `bad`, and no alarm looks at it. After `0x` stand the digits of the
manual, whatever `scale` is. `read` names the values that are outside their range, and `--raw` says when the
registers hold one of the usual numbers. A float that is "not a number" is `bad` without a word.

## When a value is wrong

| What you see | Look at |
| --- | --- |
| `offline` | address, port, network; whether the device allows another connection |
| `offline`, and `--raw` names another station | the station number |
| `bad` | the area, and an address beside the right one: `--raw` says what the device answers |
| ten or a hundred times the display | `scale` |
| about 65536 where a little below 0 is meant | `i16` instead of `u16` |
| -3276.8, 6553.5 or another end of what fits into the registers | a number that means "no value": `absent` |
| a huge or tiny number, or one that jumps | type and order: `--raw` |
| the value of the line above or below in the manual | the manual counts from 1 |
| nothing of `--raw` is in the range | another length: write `u32` for `u16`, or the other way round, and ask again |

A counter of 64 bits is exact up to 2^53, about nine million billion; beyond that the last digits are lost.

When every value was right twice, `stationowl serve` collects them: see
[watching the plant](4-running.md).

## A device that tells an MQTT broker

Such a device is not asked: it tells its values to a broker, and stationowl listens there. Look up the
address of the broker, the topic of each value, whether the payload is a number or JSON, and how often
the device speaks. `stale` is two or three times that.

```plant wells.plant
plant "First broker"

unit W1 "Well" medium water
  pump P "Pump" flow 60 m3/h pressure 6 bar
  node collector "Collecting pipe"
  connect P to collector
  measure pressure PT on P range 0..10 bar
  state RUN on P values stopped, running
  alarm PT > 8 bar delay 5 s "Pressure high"
  source mqtt "192.168.1.60:1883"
    PT topic "wells/{number}/pump" field "pressure.bar" stale 60 s
    RUN topic "wells/{number}/pump" field "state" stale 60 s
```

Here too the simulator can play the device and its broker:

```console
$ stationowl sim wells.plant --serve --port-base 15030 &
mqtt 192.168.1.60:1883 is at 127.0.0.1:15030 (2 values, 1 topic)
$ stationowl read wells.plant --device 192.168.1.60:1883=127.0.0.1:15030
tag     value    unit  quality
W1/PT   6.00     bar   good
W1/RUN  running        good
2 of 2 values good
```

`read` listens for ten seconds. A device that speaks once in an hour is not heard by it, but by `serve`.
A user and a password stand in variables of the environment, see [the language](../LANGUAGE.md).

If the broker speaks TLS, mostly on port 8883, write `source mqtt tls "broker.example:8883"`. The host must be
the one in the certificate of the broker. Many plants have an authority of their own: ask for its certificate
(a PEM file, never a key) and give it with `--authority ca.pem`. stationowl shows no certificate of its own, and it
does not ask whether one was called back.

| What you see | Look at |
| --- | --- |
| `offline` | the address; the line that `serve` or `read` writes about a refused password; whether the device spoke within `stale` |
| `offline` with "signed by nobody who is trusted here" | the authority: `--authority` with its file |
| `offline` with "is not for …" | the host in the plant; the message tells the names of the certificate |
| `offline` with "does not speak TLS" | the port: 8883 is mostly TLS, 1883 is not |
| `bad` | the field, and whether the payload is a number, the name of a value, or JSON |
| `none` | the topic, letter by letter: a broker does not say that nobody speaks there |
