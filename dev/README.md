# Testing a ROM

These scripts play a finished ROM in [Flycast](https://github.com/flyinghead/flycast), in a container and with no window. They need a `naomi.zip` of your
own (`NAOMI_ZIP=file`); `flycast_run.sh` says what else.

- `strict.sh ROM NEW.nm FOLDER`: the test every ROM has to pass before it goes to a cabinet. `NEW.nm` is `build/payload/new.nm`
- `same_many.py OLD NEW FOLDER --moves --force ADDRESS`: the same fights on two ROMs, compared in every frame. The 56 original fighters must play as before
- `scenarios.py --rom ROM`: UMVC2's own tests of the added fighters, played on the arcade version
- `select_walk.lua`, `select_cells.lua`: the select screen; `play_*.lua`: what is played, each explained at its top

Old logs and pictures are not kept here. What came out is in [docs/HOW_IT_WORKS.md](../docs/HOW_IT_WORKS.md).
