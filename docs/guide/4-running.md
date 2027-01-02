# Watching the plant

`serve` reads the devices once a second, watches the alarms, keeps the history and answers on this
computer. Without `--simulate` it asks the devices that the plant names. It only reads; this
program has no code that writes to a device.

First ask every device once, here a simulated one:

```console
$ stationowl sim water --serve --port-base 15020 &
modbus tcp 10.0.0.5:502 is at 127.0.0.1:15020 (4 values, 1 station)
$ stationowl read water --device 10.0.0.5:502=127.0.0.1:15020
…
```

Every value has a quality; `good` means that the device has just told it. End the simulated device again. A day
and a month should be reported later on, so write this beside the plant:

```plant water/reports.plant
report DAILY "Daily report" each day values PH/PT1
report MONTHLY "Monthly report" each month
```

Then start the server. `--data` names the folder for history, alarm states and users:

```console
$ stationowl serve water --simulate --data data &
http://127.0.0.1:8420 (4 tags, simulated)
$ sleep 3
```

What was recorded can be read at any time, also while the server runs. In this guide `…` stands
for an answer that is different every time:

```console
$ stationowl history data
…
$ stationowl history data PH/PT1 --points 3
…
$ stationowl history data --check
the history is as it was written: 1 file
nothing vouches for 2026-12-28.log yet, now 5f7d…
keep it elsewhere: whoever can write here can also write a whole new chain
```

Every file holds the hash of the one before it, so a file that is changed later is found.

What the whole plant was like at one moment, for example when an alarm came, is asked with a time at the plant,
or in UTC with a `Z` behind it: the alarms that were on and every value, as they were recorded then. Behind it may stand units or
equipment, here `PH`. Where nobody was looking it says so and tells
what was known before:

```console
$ stationowl past water --data data --at $(date -u +%FT%TZ) PH
…
```

`stationowl render water --data data --at 2027-01-02T03:12` writes the screens as they were then.

On the page the time of an entry in the journal, and of an alarm in the list, leads to the screen at that moment; a
click into a trend offers the same, and **Past** in the bar begins an hour ago. What is over stands in a dark frame with its own time; nothing can be
acknowledged or commanded there, and the alarms in the bar above stay those of now. Below the screen it plays on, up to
3,600 times as fast; the line of time shows when alarms came and went, and the arrow keys on it go ten seconds back or on.
The address holds the moment, so that it can be sent to somebody who may look at the plant. **Back to now** leads back.

After 30 days the values are deleted (`--keep 365` for a year). What the energy meters of a plant
counted stays without an end, in quarters of an hour, in `energy-….log` with one file a month.

A day that is over is closed about ten minutes after midnight, in the local time of the plant: the lowest, the mean and
the highest value of each measure, how long each machine was in each state and how often it started, the
alarms and the devices that did not answer. That stays without an end too, in `figures-….log`, and is
never changed. A server that was off closes the days it finds in the files when it is back.

## Reports

The file `reports.plant` above asks for two reports, one line for each:

```console
$ stationowl report water --data data
name     label           each
DAILY    Daily report    day
MONTHLY  Monthly report  month
```

A report tells first what stands out: what was not seen, the most frequent alarm, the longest outage. Then
come energy, alarms, hours and starts of machines, devices that did not answer, and the lowest, the mean and the highest
value of the measures behind `values`. `of PH` leaves out everything outside of this unit. A line that is written today
also tells of earlier days, because figures are kept for everything.

From the day after the first one on, `stationowl report water --data data DAILY` shows the last day that is over,
`--of 2027-01-02` another one, and `--csv` gives one figure a row. On the page it stands under **Reports**. **Print** makes
paper of it, or a PDF when the browser is told to print to a file. Nothing is sent anywhere.

## Who may do what

With the first user everybody has to sign in. The roles are `view`, `operate` (acknowledge and
shelve alarms) and `admin` (change the plant). The password is read from the input:

```console
$ echo "a long password" | stationowl user add data ada admin
ada may admin now
$ echo "another password" | stationowl user add data ben operate
ben may operate now
$ stationowl user list data
name  role
ada   admin
ben   operate
```

## What moves

A pipe is wide and dotted, and moves, where the values prove a flow: a pump that runs, or a flow or
power above zero, and from there on as long as there is one way only. A thin pipe says "nothing
flows, or nobody knows". An alarm blinks until somebody acknowledges it. The menu "Motion" in the bar
stops all movement, and so does the setting for less motion of your system; the drawing says the
same without it. Nothing moves while the connection is lost.

## What stands beside a screen

Up to four values stand large beside a screen, with their normal range between the limits of their
alarms and the last hour as a line. They follow from the text: values with an alarm come first, by
priority, then power and flow. In a field of equal units each value has a bar, and one that is not
like the others has a dark frame. That frame is no alarm.

## Photos

A photo helps to find the right pump on site. Put a PNG, JPEG or WebP of up to 2 MB into a folder
`photos` beside the text of the plant and name it at the equipment, `pump P1 photo "p1.jpg"`. It
stands in the faceplate below the values, a click shows it large, and `stationowl review` tells when
a file is missing. Whoever may see the plant can see its photos, and a photo from a telephone often
says where and when it was taken; remove that first if it matters. A changed photo needs no
`apply`, a new name does. The server looks for the files beside the plant that it was started with.

## Commands

Where the plant names commands, a program of its own, `stationowl-command`, can switch an equipment,
so far only in the simulator and never a real device. It is not part of the installation. While it
runs, the faceplate shows the commands to those who were given the permission; no role brings it. The
password is typed once more, a command is chosen and then confirmed within 20 seconds, and the page
says whether the equipment showed the effect. A command that is held back says why. Every step
stands under Journal, Commands. While the plant is simulated, every view says so in a line at the
top. See "Commands" in the [language](../LANGUAGE.md).

## From another computer

The server listens on 127.0.0.1 only. From elsewhere it is reached through a tunnel, for example
`ssh -L 8420:127.0.0.1:8420 plant-computer`, and then <http://127.0.0.1:8420>.
