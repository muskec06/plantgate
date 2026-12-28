plantgate for Linux, 64 bit (x86_64)

plantgate watches a plant that is written as a short text: values, alarms, history, screens.
It only reads from devices. It is not a safety system. See LICENSE for who may use it.

Try it without installing anything:

  ./plantgate serve examples/hydraulic-unit --simulate
  and open http://127.0.0.1:8420

Install it as a service (systemd):

  sudo ./install.sh       says what it puts where and starts nothing
  sudo ./uninstall.sh     takes the program away and leaves plant and data

A new version: unpack it and run its install.sh, then `systemctl restart plantgate`.
Your plant, options and data are kept. Before that, a backup:

  sudo -u plantgate plantgate backup /var/lib/plantgate /tmp/plantgate.tar

Your own plant: /etc/plantgate/plant/*.plant. The language is on one page: ./plantgate card
Check it with `plantgate check /etc/plantgate/plant`. While the service runs, `plantgate apply`
changes the plant without a gap; what was applied last is what runs after a restart, not the
folder. To read real devices, take --simulate out of /etc/plantgate/options.
