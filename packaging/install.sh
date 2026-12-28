#!/bin/sh
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# Puts plantgate on this computer. What is there already and could be yours is kept.
set -eu
cd "$(dirname "$0")"
[ "$(id -u)" = 0 ] || { echo "install: run it as root (sudo ./install.sh)"; exit 1; }
sha256sum --quiet -c SHA256SUMS || { echo "install: this folder is not as it was packed"; exit 1; }

install -m 755 plantgate /usr/local/bin/plantgate.new
mv /usr/local/bin/plantgate.new /usr/local/bin/plantgate
echo "program   /usr/local/bin/plantgate ($(/usr/local/bin/plantgate --version))"

if ! id plantgate >/dev/null 2>&1; then
  useradd --system --user-group --home-dir /var/lib/plantgate --no-create-home --shell /usr/sbin/nologin plantgate
fi
echo "user      plantgate, without a password and a shell"

install -d -m 755 /etc/plantgate
if [ ! -e /etc/plantgate/plant ]; then
  install -d -m 755 /etc/plantgate/plant
  install -m 644 examples/hydraulic-unit/plant.plant /etc/plantgate/plant/plant.plant
  echo "plant     /etc/plantgate/plant, an example; put your own there"
else
  echo "plant     /etc/plantgate/plant, kept"
fi
if [ ! -e /etc/plantgate/options ]; then
  install -m 644 options /etc/plantgate/options
  echo "options   /etc/plantgate/options: simulated, no device is asked"
else
  echo "options   /etc/plantgate/options, kept"
fi
install -d -m 700 -o plantgate -g plantgate /var/lib/plantgate
echo "data      /var/lib/plantgate"

if [ -d /etc/systemd/system ]; then
  install -m 644 plantgate.service /etc/systemd/system/plantgate.service
  echo "service   /etc/systemd/system/plantgate.service, neither started nor enabled"
  if [ -d /run/systemd/system ]; then systemctl daemon-reload; fi
fi
cat <<'T'

Next:
  systemctl enable --now plantgate          start it now and with the computer
  sudo -u plantgate plantgate user add /var/lib/plantgate <name> admin
  http://127.0.0.1:8420                     only from this computer; from another one:
                                            ssh -L 8420:127.0.0.1:8420 <this computer>
T
