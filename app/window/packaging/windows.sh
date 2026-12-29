#!/bin/bash
# Builds the app for Windows, on Linux: packaging/windows.sh <folder for umvc2-naomi.exe>. One file, nothing to install.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$root"
target=x86_64-pc-windows-gnu
# GCC's own library goes inside.
export RUSTFLAGS="-C link-arg=-static-libgcc"
cargo build --locked --release --target $target -p umvc2-naomi
exe=${CARGO_TARGET_DIR:-target}/$target/release/umvc2-naomi.exe
# Only what every Windows 10 has may be asked for.
if x86_64-w64-mingw32-objdump -p "$exe" | grep "DLL Name" | grep -iE "libgcc|libstdc|winpthread|vcruntime|msvcp"; then exit 1; fi
cp "$exe" "$out/"
