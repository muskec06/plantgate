# What has to be done on the machines

Oil, bearings and filters wait for hours, for starts or for a date. This page writes such work into the plant, sees how
much of each limit is used up, and writes down that it was done.

```plant shop/plant.plant
plant "Shop"
time utc +03:00

unit S "Compressors"
  motor M1 "Compressor"
  filter F1 "Air filter"
  state RUN "Compressor" on M1 values stopped, running
  measure hours H "Running hours" on M1 range 0..200000 h

service OIL "Change the oil" on S/M1 every 2000 h or 1 year
service BELT "Look at the belt" on S/M1 every 500 starts
service ELEMENT "Change the element" on S/F1 every 4000 h of S/M1

source modbus tcp "192.168.1.90:502"
  S/H input 0 u32
  S/RUN input 2 u16
```

- It is due when the **first** of its limits is reached. The numbers are those of the manual of the machine;
  stationowl knows none.
- A counter of hours in the device counts, where there is one: it goes on while nobody looks. Without one the hours
  are those of the state.
- What does not run by itself names what does: `of S/M1`.

```console
$ mkdir shop-data
$ stationowl service shop --data shop-data
state    service       what to do          used                                         last done
unknown  S/M1/OIL      Change the oil      not known, of 2000 h; not known, of 1 years  never written down
unknown  S/M1/BELT     Look at the belt    not known, of 500 starts                     never written down
unknown  S/F1/ELEMENT  Change the element  not known, of 4000 h                         never written down
```

Nothing is known yet. Somebody knows when the oil was changed and what the counter showed:

```console
$ stationowl service shop --data shop-data S/M1/OIL --done --by ada --at 2026-06-01 --hours 5120 --note "46 l"
entry 1: S/M1/OIL was done 2026-06-01 12:00, ada
```

An entry is never changed or deleted. One that was wrong is taken back by a second one, and both stay:

```console
$ stationowl service shop --data shop-data --take-back 1 --by ada --note "it was the other compressor"
entry 1 of S/M1/OIL is taken back
$ stationowl history shop-data --check
the history is as it was written: 0 files
the services are as they were written: 2 lines, now 5f7d…
```

## On the page

A server with `--data` shows all of it under **Maintenance**: what is due, what is due soon, then the rest, each with a bar
for each limit. **Done…** writes down that it was done, and a click on the last entry shows all entries of this machine.
The bar at the top says how many are due. That is no alarm: it is not in the alarm list and nothing blinks.

- Who may acknowledge alarms may write down and take back (`operate`, `admin`); `view` only looks. Both stand in the
  journal.
- The sums are those of the days that are over, a counter in the device is read now. "At least" says that some of the time
  nobody looked.
- A daily or monthly [report](4-running.md) tells what became due and what was done in its time.
- Nothing is sent anywhere.
