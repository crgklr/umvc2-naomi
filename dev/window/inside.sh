#!/bin/bash
# The part of ride.sh that runs in the container.
set -u
export DISPLAY=:9 HOME=/tmp/home XDG_RUNTIME_DIR=/tmp LIBGL_ALWAYS_SOFTWARE=1 APPIMAGE_EXTRACT_AND_RUN=1
mkdir -p $HOME/Downloads
Xvfb :9 -screen 0 1600x1000x24 >/dev/null 2>&1 & sleep 1
picture() { import -window root "/out/$1.png"; }
if [ -n "${VERSION:-}" ]; then
    python3 /dev-scripts/window/release.py /umvc2 "$VERSION" 8034 >/tmp/page.txt & until grep -q ready /tmp/page.txt; do sleep .2; done
    export UMVC2_NAOMI_FROM=http://127.0.0.1:8034
fi
/app.AppImage >/out/app.log 2>&1 & sleep 5
picture 1
python3 /dev-scripts/window/drag.py /out/roms/mvc2.bin /out/roms/cvs2.bin >/dev/null 2>&1 & sleep 1.5
xdotool mousemove 60 50 mousedown 1
for x in 80 140 250 400 520 530; do xdotool mousemove $x $((x * 4 / 5 + 20)); sleep .15; done
sleep .4; xdotool mouseup 1; sleep 4; picture 2
rom="/out/roms/Ultimate_Marvel_vs._Capcom_2.bin"
python3 /dev-scripts/memory.py --exe umvc2-naomi --seconds 600 >/out/memory.txt & watch=$!
sleep 1; start=$(date +%s.%N)
xdotool mousemove 848 800 click 1
sleep "${PICTURE_AT:-1.5}"; picture 3
for _ in $(seq 6000); do [ -e "$rom" ] && break; sleep .1; done
took=$(echo "$(date +%s.%N) - $start" | bc 2>/dev/null || python3 -c "import time; print(round(time.time() - $start, 1))")
sleep 4; kill $watch; wait $watch; picture 4
{ echo "after $took s:"; sha256sum "$rom"; ls -A /out/roms; find $HOME -type f | xargs -r ls -l; cat /out/memory.txt; } >/out/result.txt 2>&1
pkill -x umvc2-naomi; exit 0
