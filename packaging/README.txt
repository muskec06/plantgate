stationowl for Linux, 64 bit (x86_64)

stationowl watches a plant that is written as a short text: values, alarms, history, screens.
It only reads from devices. It is not a safety system. See LICENSE for who may use it.

Try it without installing anything:

  ./stationowl serve examples/hydraulic-unit --simulate
  and open http://127.0.0.1:8420

Install it as a service (systemd):

  sudo ./install.sh       says what it puts where and starts nothing
  sudo ./uninstall.sh     takes the program away and leaves plant and data

A new version: unpack it and run its install.sh, then `systemctl restart stationowl`.
Your plant, options and data are kept. Before that, a backup:

  sudo -u stationowl stationowl backup /var/lib/stationowl /tmp/stationowl.tar

Your own plant: /etc/stationowl/plant/*.plant. The language is on one page: ./stationowl card
Check it with `stationowl check /etc/stationowl/plant`. While the service runs, `stationowl apply`
changes the plant without a gap; what was applied last is what runs after a restart, not the
folder. To read real devices, take --simulate out of /etc/stationowl/options.
