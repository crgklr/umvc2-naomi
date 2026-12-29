#!/bin/bash
# Builds the app for Linux and packs it: packaging/linux.sh <folder for the AppImage> <appimagetool> <AppImage runtime>.
# The result runs on systems as old as the one it is built on, and newer. Fonts and graphics come from the system.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$here/../..
mkdir -p "$1"
out=$(cd "$1" && pwd)
tool=$(realpath "$2") runtime=$(realpath "$3")

cd "$root"
cargo build --locked --release -p umvc2-naomi

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
app=$work/umvc2-naomi.AppDir
install -D "${CARGO_TARGET_DIR:-target}/release/umvc2-naomi" "$app/usr/bin/umvc2-naomi"
install -Dm644 -t "$app/usr/share/licenses/umvc2-naomi" ../LICENSE ../NOTICE.md window/assets/fonts/OFL.txt window/assets/fonts/OFL-LiberationMono.txt
install -Dm644 -t "$app" "$here/umvc2-naomi.desktop" "$here/umvc2-naomi.png"
ln -s umvc2-naomi.png "$app/.DirIcon"
ln -s usr/bin/umvc2-naomi "$app/AppRun"
# A build machine may not let it mount itself.
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tool" --no-appstream --runtime-file "$runtime" "$app" "$out/umvc2-naomi-x86_64.AppImage"
