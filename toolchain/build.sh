#!/bin/bash
# Makes the compilers that come with the app: build.sh [linux] [windows] [macos]. They come to build/compiler/SYSTEM/. It takes about ten minutes for
# each, and only has to be done once. Linux and Windows are made in a container, with Podman or Docker; a Mac makes its own, and needs only Xcode's
# command line tools. JOBS says how many compilers run at the same time, MEMORY how much the container may take.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd) top=$(cd "$(dirname "$0")/.." && pwd)
if [ $# = 0 ]; then set -- linux windows; fi
for system in "$@"; do
    out=$top/build/compiler/$system
    rm -rf "$out"; mkdir -p "$out"
    if [ "$system" = macos ]; then
        out=$out-$(uname -m) work=$top/build/compiler/work
        rm -rf "$out" "$work"; rmdir "$top/build/compiler/macos"; mkdir -p "$work"
        (cd "$work" && "$here/sources.sh")
        "$here/compilers.sh" macos "$work" "$out"
        rm -rf "$work"
        continue
    fi
    run=$(command -v podman || command -v docker)
    "$run" build --target "$system" -t "umvc2-naomi-compiler-$system" ${MEMORY:+--memory "$MEMORY"} --build-arg JOBS="${JOBS:-4}" "$here"
    container=$("$run" create "umvc2-naomi-compiler-$system" true)
    "$run" cp "$container:/out/." "$out"
    "$run" rm "$container" >/dev/null
done
ls -l "$top"/build/compiler/*
