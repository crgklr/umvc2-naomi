#!/bin/sh
# Every fighter of the game in computer fights, on two ROMs: dev/same_all.sh ROM_A ROM_B FOLDER FIRST LAST. Teams FIRST to LAST of the ten below,
# or with PLAYER=play_moves.lua of the eighteen that put every
# changed fighter in front, and 19 to 24, best with AIM=1, the fighters whose changed moves are rare.
# With a counting build as ROM_A and - as ROM_B it only plays them: dev/calls.py FOLDER then lists the calls.
cd "$(dirname "$0")/.."; a=$1 b=$2 out=$3; two="a b"; [ "$b" = - ] && two=a
c=${a%.bin}.txt; [ -f "$c" ] && { COUNT="$(head -1 "$c") $(($(wc -l < "$c") - 1))"; export COUNT; }
teams() { if [ "${PLAYER:-}" = play_moves.lua ]; then cat <<'T'
01 05 0a 0b 0e 10
05 01 0c 0a 11 12
0a 14 1b 0b 1c 22
0b 24 25 0e 26 29
0e 2b 2d 10 30 32
11 35 36 12 37 13
14 15 17 1b 20 23
1c 2e 34 22 38 3a
24 0b 01 25 0a 05
26 0c 12 29 11 0e
2b 1b 22 2d 1c 14
30 25 26 32 24 29
35 2d 32 36 2b 30
37 20 35 13 17 36
15 23 2e 17 13 38
20 34 3a 23 15 37
2e 00 02 34 03 04
38 06 07 3a 08 09
01 0a 22 1b 30 29
22 1b 29 0a 01 30
30 01 22 29 1b 0a
36 13 35 3a 0a 22
3a 35 13 36 01 1b
13 36 3a 35 29 30
T
else cat <<'T'
00 01 02 03 04 05
06 07 08 09 0a 0b
0c 0d 0e 0f 10 11
12 13 14 15 16 17
1b 1c 1d 1e 1f 20
21 22 23 24 25 26
27 28 29 2a 2b 2c
2d 2e 2f 30 31 32
33 34 35 36 37 38
39 3a 01 1b 2b 33
T
fi; }
i=0; teams | while read -r t; do i=$((i+1)); [ $i -ge $4 ] && [ $i -le $5 ] || continue
  for r in $two; do eval rom=\$$r; echo "$i $r $rom $t"; done; done | xargs -P "${JOBS:-4}" -L 1 sh -c 'n=$0; r=$1; rom=$2; shift 2
  CPUS=${CPUS:-2.5} FAST=1 SKIP=9 TEAMS="$*" dev/flycast_run.sh "$rom" '"$out"'/$n$r ${SECS:-27} 40 ${PLAYER:-play_teams.lua} > /dev/null'
[ "$b" = - ] && exit; bad=0; for i in $(seq $4 $5); do printf 'team %s: ' $i; python3 dev/same.py $out/${i}a/log.txt $out/${i}b/log.txt || bad=1; done; exit $bad
