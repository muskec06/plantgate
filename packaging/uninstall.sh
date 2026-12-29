#!/bin/sh
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# Takes the program and the service away. The plant, its data and the user stay.
set -eu
[ "$(id -u)" = 0 ] || { echo "uninstall: run it as root (sudo ./uninstall.sh)"; exit 1; }
if [ -d /run/systemd/system ] && [ -e /etc/systemd/system/stationowl.service ]; then
  systemctl disable --now stationowl
fi
rm -f /etc/systemd/system/stationowl.service /usr/local/bin/stationowl
if [ -d /run/systemd/system ]; then systemctl daemon-reload; fi
echo "uninstall: ok; still there: /etc/stationowl, /var/lib/stationowl and the user stationowl"
