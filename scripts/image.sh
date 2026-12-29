#!/usr/bin/env bash
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
# Makes the image stationowl:<version> from the package (scripts/package.sh first) and tries it.
# Nothing is sent to a registry.
set -euo pipefail
cd "$(dirname "$0")/.."
packages=(target/package/stationowl-*-x86_64-linux.tar.gz)
[ -f "${packages[0]}" ] || { echo "image: run scripts/package.sh first"; exit 1; }
version=$(basename "${packages[0]}" -x86_64-linux.tar.gz) image=stationowl:${version#stationowl-}
folder=$(mktemp -d) name=stationowl-image-test-$$
clean() { docker rm -fv "$name" >/dev/null 2>&1 || true; docker volume rm "$name" >/dev/null 2>&1 || true; rm -rf "$folder"; }
trap clean EXIT
tar -xzf "${packages[0]}" -C "$folder" --strip-components=1
mkdir "$folder/data"
docker build --quiet -f packaging/Dockerfile -t "$image" "$folder" >/dev/null

run=(--network host --read-only --cap-drop ALL --security-opt no-new-privileges -v "$name:/data")
start() { docker run -d --name "$name" "${run[@]}" "$image" serve /plant --data /data --simulate --port 0 >/dev/null; }
wait_for_value() {
  for _ in $(seq 40); do
    address=$(docker logs "$name" 2>/dev/null | grep -om1 'http://127.0.0.1:[0-9]*' || true)
    if [ -n "$address" ] && curl -s --noproxy '*' "$address/api/values?of=HPU/PT1" | grep -c '"quality":"good"' >/dev/null; then
      # what was read is written down a moment later
      sleep 1
      return
    fi
    sleep 0.5
  done
  docker logs "$name"; echo "image: no value after 20 s"; exit 1
}
start; wait_for_value
docker rm -f "$name" >/dev/null
# the data outlive the container
start; wait_for_value
docker exec "$name" /stationowl history /data --check >/dev/null || { echo "image: the history does not hold together"; exit 1; }
files=$(docker exec "$name" /stationowl backup /data /data/saved.tar)
[[ $files == "ok: 3 files"* ]] || { echo "image: $files"; exit 1; }
echo "image: ok ($image, $(($(docker image inspect -f '{{.Size}}' "$image") / 1000)) kB)"
