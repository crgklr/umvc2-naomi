# How the game gets onto the board

This brings the fighters, balance and stages of [UMVC2](https://github.com/djultra64/UMVC2) by djultra64 to the arcade version, on real hardware, without its menus
and training mode. The result is a ROM of its own; the original is only read. It is 178.9 MB, 35.7 MB more than the original.

The complete ROM has been played on a real NAOMI (Dec 28, 2026).

| Folder | What is in it |
|---|---|
| `upstream/` | UMVC2 and the decompilation it is based on, unmodified |
| `board/` | The part written for the cabinet: loading and playing sounds, stages and fighters, the select screen, the badge. `board/changes/` has the few places of UMVC2's and Capcom's files that become something else |
| `converters/` | What runs UMVC2's own converters, which make its files out of those of Capcom vs. SNK 2 |
| `toolchain/` | Builds the compiler that comes with the app |
| `app/engine/` | Compiles all of this and makes the ROM |
| `app/window/` | The window |
| `dev/` | Tests of a finished ROM in an emulator |

## Compiling UMVC2

Capcom's program and Sega's libraries stay as they are. `app/engine/src/compile/` takes UMVC2's own source, switches on what applies to a cabinet, compiles every
file twice (as the plain arcade game, and with Ultimate) and compares the two function by function. What comes out the same stays in the ROM and is used there. The
rest (274 functions, 217 KB with the new fighters) goes to unused memory (0C3B7000 to 0C3FB000, 272 KB) by a second entry in the ROM header's load list, and each
replaced function starts with a jump to its new version. UMVC2's `ultimate_*.c` compile unmodified, and its own corrections (`fmac.py`) are made first, as in a PC
build. Addresses come from `symbols.txt` of the [decompilation by gibletto and contributors](https://github.com/gibletto/mvc2-naomi-dc).

- Which blocks are on (`cook.rs`): UMVC2's "any port" blocks in the fight's files, and of its "Dreamcast data" blocks those that ask `ultimate_active()`. It stops if a
  change has no address or a variable cannot be found.
- Always Ultimate, but for the fight with Abyss, which has the original rules as in UMVC2.
- Not taken: training, menus, points, wide screen, random select, the color editor, team rules, rematch, stage choice.
- 50 functions of Capcom's take a value nobody set, so whatever is left on the stack or in a register. That depends on the functions around them, and ours leave other
  things there. UMVC2 gives all of them a value (47 in its `unset_locals.tsv`, three in the source), so they are replaced as well. One mattered: `hit_data_set` writes
  a byte through such a pointer into the stack frame of `hit_ck_side`. In Capcom's build nothing reads that byte; in ours it was a loop's variable, and once in 24
  fights a fighter's shots hit each other.
- `program.rs` finds out what a jump would destroy before it is written. A routine that is too short for one gets a short jump to a full one nearby.

The compiler is the SH-4 GCC of DragonMinded's libnaomi toolchain. libnaomi itself is not linked.

**The converters** are UMVC2's own C, too. They are compiled with the same compiler, and run on a small SH-4 inside the app (`machine.rs`). So their result is the same
on every computer, and code that was just downloaded can reach nothing of the computer it runs on.

**A new version of UMVC2** goes the same way on the computer of whoever makes a ROM. If something in it is unknown here, the app says so and uses the last version that
worked.

## Making the ROM

Nothing that is made of the games' data is in the app. It is all made from the two ROMs, in a file next to the first one, which only gets its name when it is whole.
For the built-in version of UMVC2 its SHA-256 has to be the one the app was built with.

- **The title** (`title.rs`): UMVC2 recolors while it draws. Here the same formulas change the title's textures in the ROM, and the lettering is a second part of the
  MARVEL model. Also red: the opening's ball of water and the staff roll's water. The grown model file is at the end of the ROM.
- **The badge** under the clock: UMVC2's own code in `disp.c` decides when it is there. `board/arcade_badge.c` draws it with Sega's library: two models added to the HUD's
  file (DM00), the shadow and the lettering, at UMVC2's place, size and depth.
- **The ROM's name and ID** are its own (BUM2), so a front end sees a separate game. Free play, the whole cast and the region USA are built in.
- **From MAME's chips** (`chips.rs`): the cartridge unpacks six of its files itself, and the netboot ROM has them unpacked. The app does the same, and the result is the
  netboot ROM to the last byte.

### Files from Capcom vs. SNK 2
They come from the NAOMI version of the game (`BDV0`, 159,383,552 bytes). The Dreamcast disc UMVC2 asks for is not needed.

- The file table is at 0x149944: 369 pairs of address and size. Fighter n: portraits 15+n, art 123+n, voices 321+n.
- Move and hit data are not in the table: a block at 0x240000 has one packed file per fighter, unpacked by the game's own routine at 0C038B18.
- Every file of a fighter has its Dreamcast size, padded to 32 bytes. UMVC2's converter builds and accepts all four fighters from them, and its voice test passes.
- Stages: see [STAGES.md](STAGES.md). Music and sounds: see [MUSIC.md](MUSIC.md). Both are used in their own compressed form.

## The added fighters: Kyosuke, Yun, Maki and Vega
Fighters 59, 61, 63 and 65, as in UMVC2. Their data is 4.3 MB: files 0x100 to 0x103, places in the file table that the game never reads, stored at the end of the ROM.
The game's own tables end at fighter 59, so `arcade_file` in `board/arcade_fighters.c` gives the file of a fighter past that; the same file answers what UMVC2's code
asks its PC host. The largest file is 1.17 MB and a fighter's place in memory has 1.27 MB for it, so all six fighters of a match can be added ones, the same one twice
or three times included. The code no longer fits the hole in the program (96 KB) and is stored at the end of the ROM too.

**UMVC2's tests on the arcade.** UMVC2 checks its fighters with scripts that press a list of buttons in a match and say what must follow: which animation in
which frame, the life, the meter, the hits (`upstream/UMVC2/ports/tests/scenarios`). `dev/scenarios.py` runs those scripts unchanged, but against this ROM in
Flycast: it plays the presses from a saved state at the start of a round and hands them the arcade's memory. Two things differ from the PC and are allowed for:
the arcade reads its buttons two frames later, and the frame in four that the game runs twice falls elsewhere, so a case may be played at each of the four places.

State on Dec 28, 2026, on the build before the stages and the select screen were added (the fighters' code is the same except for the guard named below):

| Tests | Played | Pass | The rest |
|---|---|---|---|
| Yun, with his dash, jump kick and the moves with Yang | 178 | 171 | 4 entrances and a picture of the PC's screen cannot be read this way; `link` was not played to its end (2) |
| Vega | 177 | 172 | 3 entrances and the entrance in `mirror`; `roll-guard`: 5 points of chip damage, the test expects 4. It depends on the distance: with the rival walking in 5 to 16 ticks later, one of the middle hits does not reach and it is 4, as in the test; at 20 ticks it is 3. So not a fault in the damage or the boxes as far as can be seen |
| Kyosuke: moves, kicks, throws, Final Symphony | 139 | 136 | 3 tags: only UMVC2's check of a field that the home versions alone use. The check is corrected, the three were not played again |
| Maki | 263 of 330 | 260 | 3 want sounds. `run-hop-low-guard` and `team-1` failed at the first place of the double frame and pass at the second (complete ROM, `--phases 4`) |
| Damage of launchers, air chains, throws, supers | 28 | 28 | |
| Each normal of Kyosuke and Yun | 37 of 72 | 30 | 2 are two-hit normals, 5 were pressed at the wrong moment by the test |

Not played: `throws` (180 cases; the throws in the lists above pass), Maki's last 67, the normals of Maki and Vega, entrances and win poses (`--scenes`), the
winner's screen and the next match, long random fights with moves of the four. The computer played teams of the four for 12,000 frames without a crash
and used specials, supers, tags and air moves of each.
**The other 56:** 27 fights with every one of them, 1,200 frames each, against the ROM before the new fighters and stages: the same to the last byte in every
frame. `dev/same_many.py OLD NEW FOLDER --moves --force ADDRESS`; without `--force` (the address of `arcade_stage_force`) the two ROMs draw different stages,
which use up the random numbers differently, and nothing can be compared. The damage routine is right too (3,000 random hits).

UMVC2 has the computer choose its lead's first move before anyone has an opponent (its issues 1, 2 and 7). Here no opponent counts as standing and not
attacking (`board/changes/fighter_cpu_play.h.txt`). Played with each of the four as the
computer's lead in the first fight of a game (`same_many.py --one --script play_first.lua`): no opponent before the fight, and it goes on normally.

## Select screen and pictures
Kyosuke is left of Dan, Yun one row above the bottom, Maki and Vega in the bottom row, where UMVC2 has them. As there, Servbot and Roll make room and take the
two open corners. Everyone else stays in the arcade's own cell (the home version moved some of them; the arcade's places are kept).

- What changes in Capcom's select, ranking and picture code is in `board/changes/`. The game's tables stay as they are; functions in `board/arcade_select.c` stand in
  front of them for numbers past 58.
- The pictures are made by UMVC2's own `fighter_art.c` from the two NAOMI ROMs. Three files for each fighter, 0.55 MB for all four, numbers 0x300 to 0x30E (from the nine
  tables of files for each character the game never reads, 0C22A264): `_pic` life bar faces and names, hyper combo and versus pictures; `_win` the ranking and win screen;
  `_sel` portrait strip, ribbon name, standing figure, globe tile.
- `_sel` is read, unpacked, to 0CC00000 when the select screen's own packed file there has been used: 0x4A000 bytes for four, and 0x5B8 for the tiles' models after them.
- The computer draws its teams from the same 64 numbers as before: the three bosses' numbers, which it never draws, stand for fighters 64 to 66 (UMVC2's tickets).
- Fighters taken and still free are a mask of their own (`arcade_free`), so the masks the game saves keep their meaning. The ranking is not saved on the arcade.
- The screen's objects come from a pool of 256, nearly all in use. It gets 12 more while the select screen loads (`more` in `arcade_select.c`), three for each added fighter.

    dev/select_walk.lua     walks the cursor with the stick, picks two teams, wins, loses, continues, fights the boss (what it can do is at its top)
    dev/select_cells.lua    both cursors over the original cells, a picture at every stop; dev/select_cells.py compares two ROMs' pictures

Seen in Flycast (Dec 28, 2026): all four picked with the stick by both players; matches through win screen, next opponent, continue, game over, name entry and the
ranking in the attract mode; 74 stops of both cursors over the original cells, every pixel outside the six changed cells as in the ROM before.
A second player joining in the middle of a game works too, on a real NAOMI. With two players picking, 11 of the pool's objects were still free at the worst.
The last fight, the ending and the ranking: played with Kyosuke, Yun and Vega, and with Maki (`TEAMS="3b 3d 41" ONE=1`, play_abyss.lua).

## Tests (Flycast 2.7, Dec 28, 2026)
Two questions. **Is a function built by GCC the same as Capcom's?** The control build replaces the same functions with Capcom's own source, built by us; the
same presses are played on it and on Capcom's code, and the memory of all six fighters is compared in every frame.

58 fights with every fighter, 239,254 frames and 5,915 hits: the same to the last byte. 109 of the 166 functions ran in them. The other 57 are mostly
rare throws, win and lose poses and single effects; 35 of them are among the 50 of `LEFTOVERS`.

The finished ROM played 34 more fights without a crash or a freeze.

Not compared, because a difference there means nothing: the draw priority (024), which Capcom's `pl_prio_set` can take from a variable it never set; the
drawing depth (0e8), which a stopped fighter keeps from the camera's shake; the address of the chain table (3f4), which moves with the code.

A longer load at startup moves the game's random numbers, so two ROMs with files of different sizes can play the same presses on different stages, and
places then differ by fractions of a pixel. Capcom's own program does the same with a grown file. The control and the plain build have the same files.

**Buttons:** the original game and the complete ROM react alike: 24 punches on each, read and acted on 2 pictures after the press every time (Flycast; not measured on a cabinet). The 2 in `scenarios.py --shift` is this delay; the PC's test presses go in without it.

**The badge:** seen in normal play, in supers, dimmed with the gauges, behind effects; absent against all three forms of Abyss (`play_abyss.lua`, through the
ending and back to the attract mode). Its texture is untouched in memory all that time. Texture memory left in a fight: about 9 of 16 MB.

**Does the balance do what UMVC2's guide says?** Same presses on Capcom's code and on the new ROM:

| Fighter | Capcom's | New |
|---|---|---|
| Sakura, transformation with 2 bars | refused | done, costs both (with 1 bar still refused) |
| Rogue, quarter circle back + both punches with 1 bar | a dash | the finisher, alone, for the one bar, 25 damage |
| Thanos, forward + heavy punch in the air, close | the punch | the throw: 11 to Captain America, who takes 30/32 of the guide's 12 |
| Jin, first speed of the dash | 16.67 | 17.50 (10 and 10.5 in the guide's units) |
| Zangief, back at step 11 of the dash | slides on | stops about 60 units shorter |
| Damage taken | | Sentinel more; Akuma, Roll, Servbot, both Wolverines, Anakaris, Spider-Man and Strider less (3,000 random hits) |

## What only the board notices

The first complete ROM stopped the cabinet as the select screen opened, though Flycast played it from end to end. The real processor stops at an
eight-byte read that does not begin at a multiple of 8, and Sega's library reads the vertices of a model that way: the globe's tiles were 244 bytes
apart. Flycast can be built to behave the same (`STRICT_MODE` in its `core/build.h`, interpreter only). `STRICT=1 RAMFILL=n dev/flycast_run.sh` uses
such a build: it also copies the processor's cache, starts with junk in memory instead of zeros, and writes `HWERROR` with the place of every read or
write the board would refuse. **Nothing goes to the cabinet before it has run that way.** It is about half the board's speed.

The same run found a routine shorter than the jump that replaces it (`stage_decide`, 4 bytes): the jump destroyed three numbers of `team_color_set`.
`program.rs` now looks for that whenever a ROM is made.
