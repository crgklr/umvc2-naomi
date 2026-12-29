# The stages UMVC2 adds

UMVC2 adds 11 stages, all from Capcom vs. SNK 2 (`ports/port/sdl/stage_mods.c`). It takes only the models (`STGxxPOL`) and textures (`STGxxTEX`) from that
game's disc. The movement of each stage is UMVC2's own C (`src/stg_*.c`), and what it adds to or moves in each scene is in `ports/port/game/stage_fill_*.c`
(Aomori's in `stage_wide.c`). The NAOMI ROM of Capcom vs. SNK 2 holds the same files, so all 11 can be had. Nothing comes from a disc or a download.

The numbers are places in the file table of Capcom vs. SNK 2 (at 0x149944 in the ROM). Textures are packed there (sizes: packed, then unpacked).

| kind | stage | models: file, bytes | count | textures: file, packed, unpacked | movement |
|---|---|---|---|---|---|
| 1 | Aomori | 171, 272,224 | 42 | 172, 830,400, 0x140000 | `stg_aomori.c` |
| 2 | Shanghai | 173, 380,096 | 60 | 174, 769,760, 0x140000 (175: other look, not used by UMVC2) | `stg_shanghai.c` |
| 3 | Nairobi | 176, 147,392 | 29 | 177, 747,520, 0x140000 (178) | `stg_nairobi.c` |
| 4 | Kinderdijk | 179, 192,576 | 97 | 180, 701,952, 0x140000 | `stg_kinderdijk.c` |
| 5 | London | 181, 341,824 | 31 | 182, 709,120, 0x140000 (183) | `stg_london.c` |
| 6 | Barentsburg | 184, 267,552 | 117 | 185, 487,712, 0x140000 (186) | `stg_barentsburg.c` |
| 7 | New York | 187, 151,520 | 13 | 188, 751,296, 0x140000 | `stg_newyork.c` |
| 8 | Osaka | 189, 244,544 | 91 | 190, 539,808, 0x140000 (191) | `stg_osaka.c` |
| 9 | Osaka Storm | 192, 258,656 | 64 | 193, 578,208, 0x138000 | `stg_osakastorm.c` |
| 10 | Burning City | 194, 130,432 | 38 | 195, 761,088, 0x130000 | `stg_fire.c` |
| 11 | Training Grid | 196, 65,440 | 1 | 197, 7,232, 0x8000 | `stg_cvs2training.c` |

**Not to be had:** the Dreamcast game's other looks of Capcom's first eight stages and its training room (its stages 9 to 16). They are Capcom's Dreamcast
files, not additions of UMVC2, and the arcade ROM has only its nine stages (files 0x315 to 0x326).

## When UMVC2 shows them

One player: every fight but the last draws from the eight original stages and the ten first of these, no stage twice in a run (`src/sel_decide.c`,
`session_stage_draw` in `ports/port/game/port_session.c`). The Training Grid is never drawn at random, only picked by hand. Two players pick from a list
in the home version's menu, whose Random draws from the same eighteen. The arcade game has no such list: its versus fights are always random.

## How they are in the ROM

The app (`app/engine/src/stages.rs`) makes one file for each stage, and puts the files at the end of the ROM (no number of `stream_tbl` is taken: the
places are in `arcade_stage_tbl`). A file has the models, what little the stage's code asks for besides, and that code itself, built to run from where it is
loaded. It goes where every stage goes, 0x0D82D000; its textures follow it, and that memory ends at 0x0DA00000. The textures stay as Capcom packed them:
they are read to the end of that memory, and the game's own `Meltw` unpacks them to their place. Always in memory are only the choice, the loader, the drawing
below and the table (`arcade_stages.c`, `arcade_stage_draw.c`, `arcade_stage_sound.c`, about 2.9 KB).

What UMVC2's PC program draws in the middle of a frame is worked out on the PC instead: `dev/stage_image.c` runs UMVC2's own `stage_fill_*.c` and
`stage_wide.c` for the picture of the cabinet and writes down the triangles, and `app/engine/src/stages/reduce.rs` then leaves out what no place of a fight's camera
can show on a 4:3 screen and joins triangles where that moves nothing by more than a few pixels (`app/engine/src/stages/reduce.rs`). Three things move and have
code of their own: Aomori's crowd (`arcade_stage_aomori.c`), the sky and the flames of the burning city (`arcade_stage_fire.c`), and the fighters'
reflections on the roof of Osaka Storm (`arcade_sprite_reflect`).

**The two looks.** London is by day or by night, Osaka lit or not, as in UMVC2: in turn from fight to fight.

**What the library wants of a model file**, and what crashed before it was right: a model needs at least one group (one with nothing left gets a speck
behind the camera), and the last word of each whole corner must be odd, as its first, because a strip that is cut in front of the camera is also walked
backward. Code that changes v must keep that bit.

**Drawing.** The corners of these models carry their light. Sega's routine for such corners (`nlObjPut_vtxcolbridge`) sends 64 bytes for each.
`arcade_stage_draw.c` sends the same corner in 32 bytes and in two thirds of the instructions. It only takes the added stages' own models. Both were run on
the PC and gave the same corners, with colors within 1 of 255. Large groups are divided into near and far, left and right, so that less of what is outside
the picture is worked on.

## A stage for a test

`arcade_stage_force` (its address is in `build/payload/new.nm`) is read when the fight's stage is decided: 0 none, 1 to 9 the game's own stage and one, 100 to
110 the kinds 1 to 11. `play_stages.lua` plays a list of them one after the other:

    STAGE="$(awk '/arcade_stage_force/{print $1}' build/payload/new.nm) 100 103" FAST=1 dev/flycast_run.sh NEW.bin build/run/x 100 1 play_stages.lua

## What each stage costs

The most of each, over 20 places of a fight's camera while the stage moves: works that move, corners drawn, bytes for the graphics
chip, those of them that can be seen through, and the instructions of the processor for the drawing, in thousands. The last columns: bytes in the ROM.

| stage | works | corners | bytes | see-through | instructions | models + code | textures |
|---|---|---|---|---|---|---|---|
| **the most of Capcom's nine** | **44** | **5,364** | **301,792** | **30,528** | **375** | | |
| Aomori | 56 | 7,202 | 264,160 | 11,840 | 404 | 296,768 | 830,400 |
| Shanghai | 19 | 4,716 | 206,720 | 1,504 | 338 | 387,488 | 769,760 |
| Nairobi | 32 | 7,142 | 252,896 | 63,264 | 372 | 219,680 | 747,520 |
| Kinderdijk | 35 | 5,948 | 201,408 | 56,672 | 339 | 230,144 | 701,952 |
| London | 20 | 4,814 | 166,304 | 6,272 | 265 | 379,104 | 709,120 |
| Barentsburg | 56 | 3,730 | 135,040 | 43,584 | 242 | 321,888 | 487,712 |
| New York | 12 | 3,951 | 144,032 | 1,184 | 200 | 170,784 | 751,296 |
| Osaka | 69 | 2,886 | 94,688 | 50,432 | 182 | 293,056 | 539,808 |
| Osaka Storm | 58 | 6,736 | 221,216 | 11,488 | 380 | 474,816 | 578,208 |
| Burning City | 30 | 6,464 | 251,712 | 37,344 | 383 | 258,656 | 761,088 |
| Training Grid | 1 | 1,934 | 108,896 | 0 | 144 | 62,976 | 7,232 |

Aomori is the one above Capcom's heaviest in the drawing (8 percent more instructions), and Aomori, Nairobi, Kinderdijk, Osaka Storm and the burning city have more
corners. None gives the chip more bytes. The see-through part is up to twice Capcom's most (stage 4); it waits in main memory
with the fighters' sprites, where a fight on Kinderdijk used 108,000 of 589,824 bytes. While a hyper combo has its own background the game does not draw the stage. A stage's textures take 1.25 to 1.31 MB of texture memory (the training grid 32 KB); Capcom's take 1.56 to 1.70 MB.
Flycast does not show whether the real board keeps 60 pictures a second.

## Music (the `sound` job's)

The arcade game asks for a stage's music in one place: `stream_req( stage_no )` in `src/s_play.c` (`fight set-up`, line 233 of the decompilation's copy). An
added stage has `stage_no` 11, and `stage_mod_id` is its kind in the table below. `stream_req` starts the song by that number, so 11 must be turned into one of
these. UMVC2 does that in `host_music_request` (`ports/port/dc/dc_adx.c`) with `stage_audio_music_slot` (`ports/port/sdl/stage_audio.c`).

| kind | stage | the track UMVC2 plays (Capcom vs. SNK 2's own of that stage) |
|---|---|---|
| 1 | Aomori | `ADX_ST00.BIN` |
| 2 | Shanghai | `ADX_ST01.BIN` |
| 3 | Nairobi | `ADX_ST02.BIN` |
| 4 | Kinderdijk | `ADX_ST03.BIN` |
| 5 | London | `ADX_ST04.BIN` |
| 6 | Barentsburg | `ADX_ST05.BIN` |
| 7 | New York | `ADX_ST06.BIN` |
| 8 | Osaka | `ADX_ST07.BIN` |
| 9 | Osaka Storm | `ADX_ST08.BIN` |
| 10 | Burning City | `ADX_ST09.BIN` and `ADX_ST0A.BIN`, in turn from fight to fight |
| 11 | Training Grid | `ADX_ST0B.BIN` |

## Seen and not seen yet (Dec 28, 2026)
Seen in Flycast at the start, both edges, a super jump, a hyper combo and the round's end: every added stage, without London's and New York's jump and
Barentsburg's and New York's round end. The last change (what UMVC2 adds is drawn from both sides, which closes the black strips beside New York's sky)
was checked in the interpreter only; it also changes Osaka, Osaka Storm and Burning City a little. The training grid has a thin dark wedge at the horizon
near its left edge. The original stages were run in the interpreter only: no pictures were compared, and nothing ran on a real board.
