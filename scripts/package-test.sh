#!/bin/bash
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# Installs the package on THIS computer, reads a value and takes it away again. Meant for an
# empty container or the machine of a CI run, so it wants to be told that:
#   PLANTGATE_THROWAWAY=yes bash package-test.sh <package.tar.gz>
set -euo pipefail
[ "${PLANTGATE_THROWAWAY:-}" = yes ] || { echo "package-test: only on a computer to throw away"; exit 1; }
[ -e /etc/plantgate ] && { echo "package-test: something is installed here already"; exit 1; }
folder=$(mktemp -d)
tar -xzf "$1" -C "$folder"
cd "$folder"/plantgate-*
must() { echo "package-test: $1"; exit 1; }
# asks without curl, which an empty container does not have
get() { exec 3<>/dev/tcp/127.0.0.1/8420; printf 'GET %s HTTP/1.1\r\nHost: localhost\r\n\r\n' "$1" >&3; cat <&3; exec 3>&-; }
wait_for_value() {
  for _ in $(seq 60); do
    if (get "/api/values?of=HPU/PT1") 2>/dev/null | grep -q '"quality":"good"'; then return; fi
    sleep 0.5
  done
  must "no value after 30 s"
}

# a damaged folder is refused
echo x >>options; ./install.sh >/dev/null 2>&1 && must "installed a damaged folder"
sed -i '$d' options
./install.sh >/tmp/install.txt || must "install.sh failed"
service=$([ -d /run/systemd/system ] && echo yes || echo no)
if [ $service = yes ]; then
  systemctl start plantgate
else
  su -s /bin/sh plantgate -c '. /etc/plantgate/options; exec plantgate serve /etc/plantgate/plant --data /var/lib/plantgate $OPTIONS' >/tmp/serve.txt 2>&1 &
  server=$!
fi
wait_for_value
# again over a running one: what is the user's stays
echo "# mine" >>/etc/plantgate/plant/plant.plant
./install.sh >/tmp/install.txt
[ "$(grep -c ", kept$" /tmp/install.txt)" = 2 ] || must "the second install does not keep what is there"
grep -q "# mine" /etc/plantgate/plant/plant.plant || must "the plant was written over"
if [ $service = yes ]; then systemctl restart plantgate; wait_for_value; fi
as="su -s /bin/sh plantgate -c"
$as "plantgate backup /var/lib/plantgate /tmp/plantgate-test.tar --plant /etc/plantgate/plant" || must "no backup"
if [ $service = yes ]; then
  systemctl show plantgate -p MemoryPeak -p NRestarts
  systemd-analyze security plantgate --no-pager | tail -1
else
  kill $server
fi
./uninstall.sh || must "uninstall.sh failed"
[ -e /usr/local/bin/plantgate ] && must "the program is still there"
[ -e /etc/plantgate/plant/plant.plant ] || must "the plant is gone"
plantgate --version 2>/dev/null && must "the program still answers"
echo "package-test: ok (service: $service)"
