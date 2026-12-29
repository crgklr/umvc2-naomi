#!/bin/sh
# Pictures of every screen, made on a display nobody sees: window/tools/look.sh [name...]
# They go to ../build/look. SIZE=900x600 gives the window that size, in pixels of the screen: at 125%,
# SIZE=1125x750 WINIT_X11_SCALE_FACTOR=1.25. The portraits are PNG files in ../build/look, if there are any.
set -eu
size=${SIZE:-1200x760}
out=../build/look/$size
mkdir -p "$out"
[ -n "${BUILT:-}" ] || cargo build -q -p umvc2-naomi --features dev
export LIBGL_ALWAYS_SOFTWARE=1 UMVC2_DEV_PORTRAITS=../build/look

Xvfb :9 -screen 0 2400x1600x24 -nolisten tcp -noreset >/dev/null 2>&1 &
screen=$!
trap 'kill $screen' EXIT
export DISPLAY=:9
until xdotool getdisplaygeometry >/dev/null 2>&1; do sleep 0.05; done
xdotool mousemove 2399 1599

# look NAME [VARIABLE=VALUE ...] SCRIPT: runs the script and takes a picture at its end. Four at a time.
turn=0 running=
look() {
    name=$1; shift
    if [ -n "$names" ] && ! echo " $names " | grep -q " $name "; then return 0; fi
    settings="UMVC2_DEV_PACE=10"
    while [ $# -gt 1 ]; do settings="$settings $1"; shift; done
    # shellcheck disable=SC2086 # the settings are several words
    env $settings UMVC2_DEV="size $(echo "$size" | tr x ' '); wait 200; $1; shot $out/$name.png; quit" \
        timeout 60 target/debug/umvc2-naomi 2>&1 | grep -v "xdg desktop settings" | sed "s/^/$name: /" &
    running="$running $!"
    turn=$((turn + 1))
    if [ $((turn % 4)) -eq 0 ]; then finish; fi
}
finish() { for job in $running; do wait "$job" || true; done; running=; }
names=$*
mvc2=/roms/mvsc2.bin
cvs2=/roms/cvs2.bin

look 1-empty "wait 600"
look 1-over "hover 0; wait 500"
look 1-one "drop $mvc2; wait 900"
look 1-checking UMVC2_DEV_PACE=500 "drop $mvc2; drop $cvs2; wait 700"
look 1-ready "drop $mvc2 $cvs2; wait 900"
look 1-zip "drop /roms/zip.7z; wait 600"
look 1-dreamcast "drop /roms/text-track01.bin /roms/dreamcast-track03.bin; wait 600"
look 1-disc "drop /roms/disc-gdl-0008.chd; wait 600"
look 1-other "drop $mvc2; drop /roms/other.bin; wait 900"
look 1-changed "drop /roms/changed-mvc2.bin /roms/size-cvs2.bin; wait 900"
look 1-ultimate "drop /roms/ultimate.bin; drop /roms/text.txt; wait 900"
look 2-start UMVC2_DEV_PACE=100 "drop $mvc2 $cvs2; wait 1200; ride; wait 1300"
look 2-middle UMVC2_DEV_PACE=40 "drop $mvc2 $cvs2; wait 900; ride; wait 2700"
look 2-late UMVC2_DEV_PACE=40 "drop $mvc2 $cvs2; wait 900; ride; wait 3900"
look 2-asking UMVC2_DEV_NEWER=works UMVC2_DEV_PACE=400 "drop $mvc2 $cvs2; wait 3000; ride; wait 900"
look 2-compiling UMVC2_DEV_NEWER=works UMVC2_DEV_PACE=40 "drop $mvc2 $cvs2; wait 900; ride; wait 1500"
look 2-stopping UMVC2_DEV_PACE=900 "drop $mvc2 $cvs2; wait 6000; ride; wait 1200; stop; wait 200"
look 3-done "drop $mvc2 $cvs2; wait 700; ride; wait 3600"
# The cartridge going in: `rode` is said as the screen comes, and the picture is taken so many ms later.
for ms in 300 900 1100 1250 1330 1400 1500 1600 2400; do look 3-in-$(printf %04d $ms) "drop $mvc2 $cvs2; wait 700; ride; rode; wait $ms"; done
look 3-unusable UMVC2_DEV_NEWER=unusable UMVC2_DEV_APP=1.1.0 "drop $mvc2 $cvs2; wait 700; ride; rode; wait 2400"
look 3-computer UMVC2_DEV_NEWER=computer "drop $mvc2 $cvs2; wait 700; ride; rode; wait 2400"
look 3-newer UMVC2_DEV_FAIL=broken UMVC2_DEV_APP=1.1.0 "drop $mvc2 $cvs2; wait 700; ride; wait 2600"
look 3-full UMVC2_DEV_FAIL=full "drop $mvc2 $cvs2; wait 700; ride; wait 2600"
look 3-broken UMVC2_DEV_FAIL=broken "drop $mvc2 $cvs2; wait 700; ride; wait 2600"
look 4-about "about; wait 900"
finish
