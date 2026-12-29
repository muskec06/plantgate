#!/bin/sh
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# Puts stationowl on this computer. What is there already and could be yours is kept.
set -eu
cd "$(dirname "$0")"
[ "$(id -u)" = 0 ] || { echo "install: run it as root (sudo ./install.sh)"; exit 1; }
sha256sum --quiet -c SHA256SUMS || { echo "install: this folder is not as it was packed"; exit 1; }

install -m 755 stationowl /usr/local/bin/stationowl.new
mv /usr/local/bin/stationowl.new /usr/local/bin/stationowl
echo "program   /usr/local/bin/stationowl ($(/usr/local/bin/stationowl --version))"

if ! id stationowl >/dev/null 2>&1; then
  useradd --system --user-group --home-dir /var/lib/stationowl --no-create-home --shell /usr/sbin/nologin stationowl
fi
echo "user      stationowl, without a password and a shell"

install -d -m 755 /etc/stationowl
if [ ! -e /etc/stationowl/plant ]; then
  install -d -m 755 /etc/stationowl/plant
  install -m 644 examples/hydraulic-unit/plant.plant /etc/stationowl/plant/plant.plant
  echo "plant     /etc/stationowl/plant, an example; put your own there"
else
  echo "plant     /etc/stationowl/plant, kept"
fi
if [ ! -e /etc/stationowl/options ]; then
  install -m 644 options /etc/stationowl/options
  echo "options   /etc/stationowl/options: simulated, no device is asked"
else
  echo "options   /etc/stationowl/options, kept"
fi
install -d -m 700 -o stationowl -g stationowl /var/lib/stationowl
echo "data      /var/lib/stationowl"

if [ -d /etc/systemd/system ]; then
  install -m 644 stationowl.service /etc/systemd/system/stationowl.service
  echo "service   /etc/systemd/system/stationowl.service, neither started nor enabled"
  if [ -d /run/systemd/system ]; then systemctl daemon-reload; fi
fi
cat <<'T'

Next:
  systemctl enable --now stationowl          start it now and with the computer
  sudo -u stationowl stationowl user add /var/lib/stationowl <name> admin
  http://127.0.0.1:8420                     only from this computer; from another one:
                                            ssh -L 8420:127.0.0.1:8420 <this computer>
T
