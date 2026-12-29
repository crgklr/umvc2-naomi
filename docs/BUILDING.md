# Building umvc2-naomi

GitHub builds every version the same way: [.github/workflows/build.yml](../.github/workflows/build.yml). No ROM is needed to build the app.

You need [Rust](https://rustup.rs) 1.100 or later, Podman or Docker, and about 6 GB of disk space.

```sh
git clone --recurse-submodules https://github.com/crgklr/umvc2-naomi
cd umvc2-naomi

# 1. The compiler for the NAOMI that comes with the app. About ten minutes for each system, and only once
toolchain/build.sh linux windows

# 2. UMVC2, compiled for the NAOMI: build/payload/payload.bin
cd app
cargo run --release -p umvc2-naomi-engine --features maintain --example maintain -- app

# 3. The packages for Linux and Windows, in a container
window/packaging/pack.sh ../packed
```

On a Mac, step 1 is `toolchain/build.sh macos` (it needs only Xcode's command line tools), and step 3 is `window/packaging/mac.sh ../packed`. Step 2 also needs
the files of `toolchain/build.sh linux` in `build/compiler/linux`, which are the same for all systems, and the package needs both kinds of Mac compiler.

To only run the app from its source after steps 1 and 2: `cargo run --release -p umvc2-naomi`. On Linux that needs the development files of fontconfig.

## Tests

```sh
cd app
cargo test                                                # no ROM needed
UMVC2_NAOMI_ROMS=/folder/with/both cargo test --release   # also makes the whole ROM, and stops it at every step
```

- `window/tools/look.sh` makes pictures of every screen, and `dev/window/ride.sh` drags two ROMs onto the packed app and presses the button. Both need no screen.
- [dev/README.md](../dev/README.md) says how to play a ROM in an emulator that is as strict as the board. **No new ROM goes to a cabinet before it has passed that.**

## When the ROM is meant to change

The app only hands out a ROM of the built-in UMVC2 if its SHA-256 is the one it was built with. After a change to `board/`, `converters/`, the engine or
`upstream/`:

1. Make the new ROM: `cargo run --release -p umvc2-naomi-engine --features maintain --example maintain -- make MVC2.bin CVS2.bin NEW.bin`. It says that it has to be
   another one, and leaves the new one there.
2. Test it with `dev/strict.sh`, and then on a cabinet.
3. Put its size and SHA-256 in `app/engine/examples/maintain.rs`.

## A new version of UMVC2

The app fetches and compiles it by itself, so nothing has to be done here while that works. When it says that a version does not fit the arcade yet, the log says
what it found that it does not know. Then take the new version into `upstream/UMVC2`, change what is needed, and go on as above.
