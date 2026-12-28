#!/bin/sh
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# Takes the program and the service away. The plant, its data and the user stay.
set -eu
[ "$(id -u)" = 0 ] || { echo "uninstall: run it as root (sudo ./uninstall.sh)"; exit 1; }
if [ -d /run/systemd/system ] && [ -e /etc/systemd/system/plantgate.service ]; then
  systemctl disable --now plantgate
fi
rm -f /etc/systemd/system/plantgate.service /usr/local/bin/plantgate
if [ -d /run/systemd/system ]; then systemctl daemon-reload; fi
echo "uninstall: ok; still there: /etc/plantgate, /var/lib/plantgate and the user plantgate"
