#!/bin/sh
# Everything a ROM has to come through before it goes to a cabinet, in an emulator that refuses what the board refuses: dev/strict.sh ROM NEW.nm FOLDER.
# Eight runs, three at a time, 45 minutes. Each line must say "0 errors". NAOMI_ZIP: see flycast_run.sh.
set -eu
cd "$(dirname "$0")/.."; rom=$1; out=$3; mkdir -p "$out"; out=$(realpath "$out")
force=$(awk '$3 == "_arcade_stage_force" { print substr($1, 2) }' "$2"); four="3b 3d 3f 41 00 01" turned="41 3f 3d 3b 0a 1b"
r() {
    d=$1 secs=$2 play=$3; shift 3
    env STRICT=1 FAST=1 SKIP=9 CPUS=3.5 EMULATORS=3 "$@" timeout $((secs + 20)) dev/flycast_run.sh "$rom" "$out/$d" "$secs" 20 "$play" </dev/null >/dev/null 2>&1 || true
    log=$out/$d/log.txt
    echo "$d: $(grep -c HWERROR "$log") errors, $(grep LOOK "$log" | tail -1 | cut -d' ' -f2) of the game, $(grep -E 'STATE|PART' "$log" | tail -1 | cut -c1-60)"
}
{
    r movesA 260 play_moves.lua RAMFILL=37 AIM=1 SEED=3 TEAMS="$four"
    r stagesA 420 play_stages.lua RAMFILL=31 STAGE="$force 100 101 102 103" STOP="PART end of 103" TEAMS="$four"
} & {
    r late 300 select_walk.lua RAMFILL=43 P2=late ENDING=wl TEAMS="3f 41 00 3b 3d 01"
    r abyss 300 play_abyss.lua RAMFILL=41 TEAMS="3b 3d 41"
    r stagesC 420 play_stages.lua RAMFILL=35 STAGE="$force 108 109 110" STOP="PART end of 110" TEAMS="$four"
} & {
    r stagesB 420 play_stages.lua RAMFILL=33 STAGE="$force 104 105 106 107" STOP="PART end of 107" TEAMS="$turned"
    r movesB 260 play_moves.lua RAMFILL=39 AIM=1 SEED=9 TEAMS="$turned"
    r ending 420 select_walk.lua RAMFILL=45 WORDS=7 ENDING=bb SCAN=9999 TEAMS="3b 3d 3f 00 01 02"
} &
wait
