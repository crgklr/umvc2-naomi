#!/bin/bash
# A whole ride in the packaged app, as a person takes it: both ROMs are dragged onto the window, the button is pressed, and the app makes the ROM.
#   dev/window/ride.sh umvc2-naomi-x86_64.AppImage MVC2.bin CVS2.bin FOLDER [podman options]
# All of it is in a container with a display of its own, nothing opens on the desktop. In the folder afterwards: pictures (1 the start, 2 both ROMs, 3 the
# ride, 4 the result), the app's log, memory.txt (what the window and its helpers took together, see dev/memory.py), and the ROM's SHA-256. The ROMs are
# copied there first, because the app writes beside them, and are gone again at the end.
# With UMVC2=folder VERSION=0.3.4 the app finds that as a new release of UMVC2 (release.py).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
app=$(realpath "$1") mvc2=$(realpath "$2") cvs2=$(realpath "$3")
mkdir -p "$4"; out=$(cd "$4" && pwd); shift 4
podman build -q -t umvc2-naomi-window -f "$here/Containerfile" "$here" >/dev/null
rm -rf "${out:?}/roms"; mkdir "$out/roms"; trap 'rm -rf "${out:?}/roms"' EXIT
cp "$mvc2" "$out/roms/mvc2.bin"; cp "$cvs2" "$out/roms/cvs2.bin"
podman run --rm --network "${NETWORK:-none}" --security-opt label=disable --memory "${MEMORY:-3g}" --cpus "${CPUS:-5}" -v "$out":/out -v "$app":/app.AppImage:ro \
    -v "$here/..":/dev-scripts:ro ${UMVC2:+-v "$(realpath "$UMVC2")":/umvc2:ro -e "VERSION=$VERSION"} "$@" umvc2-naomi-window bash /dev-scripts/window/inside.sh
cat "$out/result.txt"
