#!/bin/sh
# Runs a ROM in Flycast on a virtual screen, nothing on the desktop: dev/flycast_run.sh ROM FOLDER [seconds] [seconds between pictures] [input script in dev/]
# FAST=1: as fast as the machine can. SKIP=n: draws one picture of n + 1. CLOCK=n: the processor's MHz, 200 on the board.
# THREADS=no: runs and draws in turn, which saving and loading a state from a script needs.
# STRICT=1: with the emulator built from source in strict mode (slow): the processor's cache, and "HWERROR" for what the real processor refuses,
# such as a 32-bit read at an odd place. RAMFILL=n: the memory starts full of junk, as on the board, not of zeros.
# FILM=1: also films the whole run to film.mkv, 60 pictures a second (image umvc2-film: umvc2-flycast with ffmpeg-free).
# SOUND=1: also records what the game plays to sound.wav (44.1 kHz stereo, written to a file inside the container, nothing is heard). The run is then held
# to SOUND_SPEED percent of full speed (default 50), so that the machine keeps up and nothing is missing. With FAST=1 too, it is fast until the input
# script writes a line that begins with FIGHT. A line that begins with DONE ends the run.
# Needs build/flycast/squashfs-root (Flycast's Linux release, unpacked with --appimage-extract), the image umvc2-flycast (dev/emulators.Containerfile),
# and your own naomi.zip: NAOMI_ZIP=file. STRICT=1 needs build/flycast-strict/flycast, built from Flycast's source with STRICT_MODE in core/build.h.
# At most two emulators run at once on this computer, from whichever copy of this folder: the third waits.
mkdir -p ~/.cache/umvc2; for n in $(seq ${EMULATORS:-2}); do exec 9>~/.cache/umvc2/emulator$n; flock -n 9 && break; [ $n = ${EMULATORS:-2} ] && flock 9; done
here=$(cd "$(dirname "$0")/.." && pwd); rom=$(readlink -f "$1"); mkdir -p "$2"; d=$(cd "$2" && pwd); secs=${3:-50}
mkdir -p "$d/h/.config/flycast" "$d/h/.local/share/flycast" "$d/snap"; rm -f "$d"/snap/*
cp "${NAOMI_ZIP:?is your naomi.zip}" "$d/h/.local/share/flycast/naomi.zip"
cp "$here/dev/flycast.lua" "$d/h/.config/flycast/flycast.lua"
printf "[config]\nDreamcast.Region = 3\nSh4Clock = ${CLOCK:-200}\nDynarec.Enabled = $([ -n "$STRICT" ] && echo no || echo yes)\nrend.Resolution = 480\nrend.vsync = no\nrend.ThreadedRendering = ${THREADS:-yes}\nta.skip = ${SKIP:-0}\npvr.rend = 0\n[audio]\nbackend = $([ -n "$SOUND" ] && echo sdl2 || echo null)\n[log]\nLogToFile = no\nNAOMI = yes\nBOOT = yes\nCOMMON = yes\nVerbosity = 4\n[window]\nwidth = 640\nheight = 480\n" > "$d/h/.config/flycast/emu.cfg"
timeout $((secs + 15)) podman run --rm --init --network none -m 2500m --cpus "${CPUS:-5}" --security-opt label=disable -e HOME=/m/h -e XDG_RUNTIME_DIR=/tmp \
  -e PLAY="${5:-}" -e P2="${P2:-}" -e DUMP="${DUMP:-}" -e WATCH="${WATCH:-}" -e SEED="${SEED:-1}" -e TEAMS="${TEAMS:-}" -e COUNT="${COUNT:-}" ${HUMANS:+-e HUMANS=1} ${ONE:+-e ONE=1} ${FAST:+-e FAST=1} ${AIM:+-e AIM=1} ${FILM:+-e FILM=1} -e SCAN="${SCAN:-}" -e WORDS="${WORDS:-}" -e STAGE="${STAGE:-}" ${CHECK:+-e CHECK=$CHECK} ${ENDING:+-e ENDING=$ENDING} -e SECS="$secs" -e EVERY="${4:-5}" -e LIBGL_ALWAYS_SOFTWARE=1 -e DISPLAY=:7 $([ -n "$SOUND" ] && echo "-e SDL_AUDIODRIVER=disk -e SDL_DISKAUDIOFILE=/m/sound.raw -e SDL_DISKAUDIODELAY=$((2322 / ${SOUND_SPEED:-50}))" || echo "-e SDL_AUDIODRIVER=dummy") ${SOUND:+-e SOUND=1} -e SOUNDS="${SOUNDS:-}" \
  -v "$d":/m -v "$here/dev":/t:ro -v "$here/build/flycast/squashfs-root":/f:ro ${STRICT:+-v $here/build/flycast-strict:/s:ro -e STRICT=1} ${RAMFILL:+-e RAMFILL=$RAMFILL} -e STOP="$STOP" -v "$rom":/rom/game.bin:ro "$([ -n "$STRICT" ] && echo umvc2-flycast-build || { [ -n "$FILM" ] && echo umvc2-film || echo umvc2-flycast; })" sh -c '
  Xvfb :7 -screen 0 640x480x24 >/dev/null 2>&1 & sleep 1
  [ -n "$STRICT" ] && game=/s/flycast || { game=/f/usr/bin/flycast; export LD_LIBRARY_PATH=/f/usr/lib; }; timeout -s KILL $SECS $game /rom/game.bin & game=$!; n=0; t=$EVERY
  [ -n "$FAST" ] && { sleep 4; xdotool key --delay 150 space; }
  [ -n "$FAST" ] && [ -n "$SOUND" ] && { until grep -q ^FIGHT /m/log.txt; do sleep 0.1; done; xdotool key --delay 150 space; } &
  [ -n "$FILM" ] && ffmpeg -v error -f x11grab -draw_mouse 0 -framerate 60 -video_size 640x480 -i :7 -t $((SECS - 3)) -c:v ffv1 -y /m/film.mkv </dev/null &
  while [ $t -lt $SECS ] && kill -0 $game 2>/dev/null; do sleep $EVERY; n=$((n+1)); import -window root /m/snap/$(printf %03d $t).png 2>/dev/null; t=$((t+EVERY)); [ -n "$SOUND" ] && grep -q ^DONE /m/log.txt && exit; done; wait $game' > "$d/log.txt" 2>&1
echo "$2 exit $?; $(ls "$d/snap" | wc -l) pictures"
[ -n "$SOUND" ] && python3 -I - "$d" <<'P'
import os, sys, wave
raw = sys.argv[1] + '/sound.raw'; data = open(raw, 'rb').read(); w = wave.open(sys.argv[1] + '/sound.wav', 'wb'); w.setparams((2, 2, 44100, 0, 'NONE', None)); w.writeframes(data); os.remove(raw)
print(f'sound.wav: {len(data) / 176400:.1f} s')
P
