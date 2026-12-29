# umvc2-naomi

Play [Ultimate Marvel vs. Capcom 2](https://github.com/djultra64/UMVC2) on a real Sega NAOMI.

This app takes your own NAOMI ROMs of **Marvel vs. Capcom 2** and **Capcom vs. SNK 2** and makes a third one: UMVC2 by djultra64, as an arcade game.

1. Drop Marvel vs. Capcom 2 on the left.
2. Drop Capcom vs. SNK 2 on the right.
3. Press **TAKE YOU FOR A RIDE**.

A few seconds later `Ultimate_Marvel_vs._Capcom_2.bin` is next to your ROM. Load it on your cabinet like any other netboot ROM.

**No game comes with this app.** Bring your own ROMs. They are only read, never changed.

![The window with both ROMs in it](docs/images/window.png)
![Afterwards: the cartridge is in the NAOMI, and the ROM is ready](docs/images/ready.jpg)

## Download

Get it from the [latest release](https://github.com/crgklr/umvc2-naomi/releases/latest).

| | File | The first time |
|---|---|---|
| **Windows** 10 or later | `umvc2-naomi.exe` | Windows says it protected your PC. Click **More info**, then **Run anyway** |
| **Mac** with macOS 11 or later | `umvc2-naomi.dmg` | Drag the app to Applications and open it. After the warning, go to System Settings > Privacy & Security and click **Open Anyway** |
| **Linux** | `umvc2-naomi-x86_64.AppImage` | Make it executable: in its properties, or with `chmod +x` |

There is nothing to install. The warnings come because the app is not signed with a paid certificate.

## Always the newest UMVC2

When you press the button, the app looks for a new release of UMVC2. If there is one, it downloads the source, compiles it for the NAOMI and makes your ROM
with it. That takes up to a minute, once. Without internet, or if a new release does not work on the NAOMI yet, you get the ROM of the last one that did.

UMVC2 0.3.3, which is built in, has been played on a real NAOMI, in an earlier build of the ROM with the same game code. The ROM this app makes has passed
the same tests in a strict emulator. A newer release of UMVC2 has only passed the app's own checks.

A release that adds a fighter or a stage needs a new version of this app. It tells you when there is one, and until then you get the ROM of the last
release that worked.

## What is in the ROM

- UMVC2's balance for the 56 original fighters
- Kyosuke, Yun, Maki and Vega, with their moves, voices, portraits and places on the select screen
- UMVC2's 11 added stages with their music. As on the arcade, the game picks the stage; Training Grid is in the ROM but is never picked
- The Ultimate title screen, and the badge under the fight's clock

It is always in free play, everyone is unlocked, and the region is USA. The menus, the training mode and the widescreen picture of the PC version are
not in it. To play the original game, load your original ROM: this one has its own name and ID, so front ends show both.

## What you need

- A NAOMI with a net DIMM that holds 256 MB or more: the ROM is 179 MB
- The two games as NAOMI netboot ROMs, one `.bin` file each. They can be in a zip:

| Game | Size | SHA-256 |
|---|---|---|
| Marvel vs. Capcom 2 | 143,242,752 bytes | `2d82c41a16f8fa872f5e03f208cb4cf7023d083ac5ab97c8f2da85dfe2e9d198` |
| Capcom vs. SNK 2 | 159,383,552 bytes | `38fdb297f3c11a780d851c3a0b409cd57cc3f83c0a784deae1e4211e3a6feff5` |

For Marvel vs. Capcom 2, MAME's `mvsc2.zip` works too, and so does a `mvsc2u.zip` that has that set in it. For Capcom vs. SNK 2 it has to be the netboot
ROM: MAME's zip of that game holds only a security chip, as the game itself is on a disc. Dreamcast versions do not work.

## Good to know

- UMVC2 builds its stages for widescreen. The parts that can never be seen on a 4:3 screen are left out here, and the scenery it adds is simplified so
  that the board can draw it. Capcom's own scenery is not touched.
- The Dreamcast disc that UMVC2 asks for is not needed. The NAOMI ROM of Capcom vs. SNK 2 has the same fighters, stages and sounds.
- Please report trouble with the arcade version here, not to UMVC2.

## Thanks

- **djultra64** made [UMVC2](https://github.com/djultra64/UMVC2): the balance, the fighters, the stages, and the converters that read them. This app uses
  that code unmodified.
- **gibletto and contributors** made the [decompilation of Marvel vs. Capcom 2](https://github.com/gibletto/mvc2-naomi-dc) that all of it is built on.
- **DragonMinded** made [libnaomi](https://github.com/DragonMinded/libnaomi). The compiler in this app is that of its toolchain.
- **Olivier Galibert** and the [MAME](https://github.com/mamedev/mame) team found out how the game's cartridge packs its files.

## Building it

See [docs/BUILDING.md](docs/BUILDING.md). [docs/HOW_IT_WORKS.md](docs/HOW_IT_WORKS.md) says how the game gets onto the board.

## License

[GNU AGPL version 3](LICENSE), like UMVC2 and the decompilation. What else is in the app, and under which licenses, is in [NOTICE.md](NOTICE.md).

Not connected with Capcom, Marvel, SNK or Sega.
