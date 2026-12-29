# Sound: the added stages' music and effects, the added fighters' voices

Everything comes from the owner's Capcom vs. SNK 2 NAOMI ROM (`BDV0`), whose sound formats are the arcade Marvel vs. Capcom 2's own: SPSD streams for the
music, DTPK banks for the rest. Nothing is re-encoded. `app/engine/src/sounds.rs` makes the files and puts them in the ROM.
File numbers of Capcom vs. SNK 2 count from its table at 0x149944, ours are entries of the arcade's `stream_tbl`.

## The stages' songs
Which song is whose follows from Capcom vs. SNK 2's own table (stage n plays `ADX_ST0n`, files 292 to 302 in that order), and UMVC2 plays the same one on the
same stage. Each file's length and loudness were measured and agree with UMVC2's table of the Dreamcast songs (within 0.8 dB).

| Kind | Stage | Capcom vs. SNK 2 file | Ours | Length | Bytes | In the file, LUFS | Gain, volume |
|---|---|---|---|---|---|---|---|
| 1 | Aomori | 292 | 0x130 | 76.77 s | 1,709,184 | -7.2 | 10, 119 |
| 2 | Shanghai | 293 | 0x131 | 85.41 s | 1,899,648 | -6.8 | 10, 117 |
| 3 | Nairobi | 294 | 0x132 | 72.07 s | 1,605,696 | -8.0 | 10, 124 |
| 4 | Kinderdijk | 295 | 0x133 | 79.15 s | 1,761,664 | -9.7 | 11, 117 |
| 5 | London | 296 | 0x134 | 85.13 s | 1,893,504 | -7.7 | 10, 122 |
| 6 | Barentsburg | 297 | 0x135 | 75.88 s | 1,689,664 | -9.2 | 11, 115 |
| 7 | New York | 298 | 0x136 | 61.41 s | 1,370,496 | -8.3 | 11, 111 |
| 8 | Osaka | 299 | 0x137 | 57.11 s | 1,275,648 | -6.5 | 10, 116 |
| 9 | Osaka Storm | 300 | 0x138 | 52.21 s | 1,167,616 | -7.1 | 10, 119 |
| 10 | Burning City | 301 | 0x139 | 92.48 s | 2,055,616 | -7.8 | 10, 122 |
| 10 | Burning City, second song | 302 | 0x13A | 80.24 s | 1,785,664 | -7.3 | 10, 120 |
| 11 | Training Grid | none | none | 60.1 s | | | |

- **Missing:** the training stage's song (`ADX_ST0B`). It is on the Dreamcast disc only; the arcade game has no training. If that stage is ever used,
  `arcade_stage_song` gives it the arcade's first stage's song.
- Burning City has two songs, which take turns from fight to fight, as in UMVC2.
- The stages job calls nothing for this: `stream_req( stage_no )` in `s_play.c` asks `arcade_stage_song`, which looks at `stage_no` 11 and `host_stage_kind()`.

**How they loop.** The arcade's player (Sega's s3l) reads 8 KB of the left and the right channel in turn from the cartridge. It plays a song to its end, stops, and
starts it again two frames later, which is heard as a gap. For an added song `arcade_song_feed` tells the player before every read where to read, over the end to
the beginning, so that it never stops. For that each channel has its first 8 KB again behind its end (16 KB a song), and the last 160 samples (7 ms) are written
again: they fade out and leave the decoder as it is before the first sample, so the second time round is the same to the bit. All other bytes are Capcom's.

**How loud.** UMVC2 brings each song to the level of the arcade's own stage songs, -14.2 LUFS on average at their gain of 12. So does this: a step of gain in the
file's head is 3 dB, and the rest is volume, kept in the head at 0x3D, which a stereo song does not use. `arcade_song_vol` puts it under the game's own fades.
Measured in recordings: at volume 127 and gain 12 a song comes out 9.41 dB below its file, a step of gain is 3.01 dB, and of the volume 127 to 124 are the
same, then 0.38 dB for every two steps, more further down (110 is 3.0 dB down, 100 is 5.3, 80 is 12.4).

## The stages' effects
The 24 sounds that UMVC2's stage code asks for (numbers from 8 on: Aomori 1, Nairobi 4, London 1, Barentsburg 6, New York 1, Osaka 3, Osaka Storm 4, Burning
City 4; from files 311 to 320) are added to the arcade's common bank, file 0x33F, which is loaded once at power-on: key 0x50, channels 11 to 13, which the common
bank does not use. They are 10 dB down, as in UMVC2. `board/arcade_stage_sound.c` has UMVC2's `host_stage_se`, `_pan`, `_vol`, `_off` and `host_stage_audio`.

## The fighters' banks
| Fighter | Capcom vs. SNK 2 file | Ours | Bytes | Key |
|---|---|---|---|---|
| Kyosuke (59) | 358 | 0x12C | 387,800 | 0x70 |
| Yun (61) | 365 | 0x12D | 350,520 | 0x72 |
| Maki (63) | 357, and 7 sounds of the common bank 303 | 0x12E | 439,248 | 0x74 |
| Vega (65) | 329 | 0x12F | 356,164 | 0x76 |

UMVC2's own `fighter_audio.c` prepares them (key and level; the samples are not touched) and, compiled for the cabinet, says which sound each voice, move, hurt,
throw, tag, call, taunt, entrance and win asks for. `board/arcade_sound.c` plays them through the arcade's driver and has what UMVC2 changes in `sound.c`.
UMVC2 has no announcer lines for the new fighters' names and none are in Capcom vs. SNK 2's fighter banks, so none are added.

- **On the way to the sound memory** the banks need more room than the arcade's 0x30000 each. In a fight with one of the four they lie one behind the
  other from 0x0DB00000, at most 1,844,576 bytes, to 0x0DCC2560. The game's own place ends at 0x0DC20000 and CHAR_LZ begins at 0x0DD00000.
- **Sound memory** (8 MB): the songs' pack 2,211,680, the common bank 1,311,956, six fighters at most 1,844,516 (the four and the cast's two biggest). In all
  5,368,152, so any six fighters fit.

## Files
0x12C to 0x13A are of the 59 numbers from 0x100 that the game never reads: they are only in a table at 0C22A264 that nothing refers to. Kyosuke's and Maki's banks
lie where the common bank was, the rest is at the end of the ROM.

In all 21,060,088 bytes: the songs 18,214,400, the four banks 1,533,732, the common bank 1,311,956 (it was 925,888). The ROM grows by
20,233,040 bytes, about 12 seconds of loading on the cabinet.

## Tests
`SOUND=1 dev/flycast_run.sh` records what a ROM plays. With `play_sound.lua` it plays any sound or song by its number: `SOUNDS="0 0 9"` plays Osaka Storm's in the next
fight, `"500 10 40"` from frame 500 on.

Results (Flycast, Dec 28, 2026). Correlation 1 is the same wave.

- **Voices and effects of the four fighters:** all 175 sounds of their tables asked for by UMVC2's numbers and found in the recording at the right moment, pitch
  and wave (0.98 to 1.0000; pitches within 3 cents, the chip's own steps). 20 or so are empty places in Capcom's banks.
- **Stage effects:** all 24, 0.99 to 1.0000.
- **Songs:** all 11, 1.0000, also over the end: a difference of at most 3 in 32,768. The test jumps to 1.5 s before the end. No recording of a song's whole
  length from start to second start exists: the one tried stopped 4.5 s early, and has 17 blocks of silence that the busy computer's recorder put in.
- **The arcade's own songs** (all 11 stage songs) as in their files, 1.0000. Ryu's and Zangief's voices too. Of the common sounds and the announcer the bytes are
  unchanged; five or six of those played do not fit the test's simple model (layers, envelopes), and the comparison with a recording of the old bank was not made.

Not tested: a real fight's requests (hurt, throw, tag, call, taunt, entrance, win) one by one; the stages' own code calling the effects, their pan and volume;
`arcade_stage_song` with a real added stage (only forced from the script); the banks' way through 0x0DC20000 to 0x0DCC2560 beside everything the game may keep
there (no address of it is in the program); the attract mode with one of the four; a team of the four with the cast's two biggest banks; a real NAOMI.

In a fight on each added stage the game loads that stage's song (files 0x130 to 0x139 for kinds 1 to 10).
