# Installing

On Linux the package needs nothing else. Unpack it and look at `README.txt` in it:

- `sudo ./install.sh` puts the program into `/usr/local/bin`, an example into `/etc/stationowl/plant`
  and a service for systemd beside the others. It says so, and starts nothing.
- `sudo systemctl enable --now stationowl` starts it. It begins with the simulator; take `--simulate`
  out of `/etc/stationowl/options` to read real devices.
- Users and backups belong to the user of the service:
  `sudo -u stationowl stationowl user add /var/lib/stationowl <name> admin`.
- `sudo ./uninstall.sh` takes the program away and leaves plant and data.

There is an image for containers too. It shares the network of its host, because the server listens
on 127.0.0.1 only: `docker run --network host --read-only --cap-drop ALL -v stationowl:/data stationowl`.

stationowl is not a safety system. Protection and interlocks belong into the controller or the device.
