# Changing a running plant

Copy the text, change the copy, and ask what the change means. Here the pressure alarm gets more
margin:

```console
$ cp -r water new
$ sed -i 's/alarm PT1 < 3 bar/alarm PT1 < 3.5 bar/' new/plant.plant
$ stationowl plan water new
what it means
  PH/PT1/low comes at another moment or with another weight
what is different
  ~ alarm PH/PT1/low: limit < 3 bar -> < 3.5 bar
plan: 0 added, 0 removed, 1 changed, 1 consequence
```

The plan tests the requirements with the new text as well. The server on the page before still
runs; it takes the change over without a gap. Only an admin can do that, and it needs a reason:

```console
$ echo "a long password" | stationowl apply new --server 127.0.0.1:8420 --user ada --reason "more margin" --yes
what it means
  PH/PT1/low comes at another moment or with another weight
what is different
  ~ alarm PH/PT1/low: limit < 3 bar -> < 3.5 bar
plan: 0 added, 0 removed, 1 changed, 1 consequence
applied: revision 2 runs
$ stationowl revisions data
…
```

`stationowl apply --back` returns to the revision before. After a restart the server goes on with the
revision that was applied last, not with the folder that it was started with.

# A new version of stationowl

Stop the server, make a backup, install the new version and start it with the same folder. It reads
what older versions have written. A folder that a newer version has written is left alone by an
older one, so the way back is the backup.

# Backup

All of the data folder in one file, while the server runs:

```console
$ stationowl backup data saved.tar --plant new
ok: 10 files, 4000 bytes in saved.tar
the hashes of the passwords are in it: keep it where only you can read it
$ stationowl restore saved.tar --check
ok: 10 files, 4000 bytes, all as they were saved
$ stationowl restore saved.tar elsewhere
ok: 10 files, 4000 bytes in elsewhere
next: stationowl serve elsewhere/plant --data elsewhere/data
```

`--plant` takes the texts of the plant along and the photos that it names.

The file is a plain tar archive. `b2sum -l 256 -c contents` in the unpacked archive checks it
without stationowl.
