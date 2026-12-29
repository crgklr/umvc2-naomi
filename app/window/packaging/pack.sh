#!/bin/sh
# Both packages, in a container: window/packaging/pack.sh <folder>. Needs podman or docker.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
run=$(command -v podman || command -v docker)
"$run" build -q -t umvc2-naomi-packages -f "$here/Containerfile" "$here" >/dev/null
"$run" run --rm --security-opt label=disable --cpus "${CPUS:-6}" --memory "${MEMORY:-4g}" -v umvc2-naomi-cargo:/cargo/registry -v "$root":/work -v "$out":/out \
    -e CARGO_BUILD_JOBS="${JOBS:-4}" -e CARGO_TARGET_DIR=/work/app/target/packages -w /work/app umvc2-naomi-packages \
    sh -c 'window/packaging/linux.sh /out /opt/appimagetool /opt/runtime && window/packaging/windows.sh /out'
ls -l "$out"
