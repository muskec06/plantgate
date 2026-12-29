# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# The static program and nothing else: no shell, no system, no root. Built by scripts/image.sh
# in the unpacked package. The server listens on 127.0.0.1 only (D-052), so the container shares
# the network of its host:
#   docker run --network host --read-only --cap-drop ALL -v stationowl:/data stationowl
#   docker run … -v /my/plant:/plant:ro … stationowl serve /plant --data /data
FROM scratch
COPY stationowl /stationowl
COPY LICENSE NOTICES.txt NOTICES-rust-library.html /
COPY examples/hydraulic-unit /plant
COPY --chown=65532:65532 data /data
USER 65532:65532
VOLUME /data
ENTRYPOINT ["/stationowl"]
# an example against the simulator; name your own plant instead
CMD ["serve", "/plant", "--data", "/data", "--simulate"]
