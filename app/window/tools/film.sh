#!/bin/sh
# Films the end of a ride on a display nobody sees: window/tools/film.sh FILE.mkv
set -eu
cargo build -q -p umvc2-naomi --features dev
export LIBGL_ALWAYS_SOFTWARE=1 UMVC2_DEV_PORTRAITS=../build/look DISPLAY=:9
Xvfb :9 -screen 0 1200x760x24 -nolisten tcp >/dev/null 2>&1 &
screen=$!
trap 'kill $screen' EXIT
until xdotool getdisplaygeometry >/dev/null 2>&1; do sleep 0.05; done
xdotool mousemove 1199 400
UMVC2_DEV_PACE=22 UMVC2_DEV="size 1200 760; wait 300; drop /roms/marvel_vs._capcom_2-mvc2.bin /roms/capcom_vs._snk_2-cvs2.bin; wait 900; ride; rode; wait 4200; quit" \
    timeout 60 target/debug/umvc2-naomi >/dev/null 2>&1 &
app=$!
until xdotool search --name . getwindowgeometry >/dev/null 2>&1; do sleep 0.05; done
xdotool search --name . windowmove 0 0 >/dev/null 2>&1 || true
ffmpeg -v error -y -f x11grab -framerate 60 -video_size 1200x760 -draw_mouse 0 -i :9 -c:v libx264 -preset ultrafast -qp 0 -t 40 "$1" </dev/null &
film=$!
wait $app || true
kill -INT $film; wait $film || true
