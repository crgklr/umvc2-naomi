#!/bin/bash
# Downloads the sources of the compiler into the folder it is started in, checks them, and unpacks them.
set -euo pipefail
sum() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
get() {
    local file=$1 want=$2 from; shift 2
    for from in "$@"; do
        curl -fsSL --retry 3 --connect-timeout 20 -o "$file" "$from/$file" && [ "$(sum "$file")" = "$want" ] && break
        rm -f "$file"
    done
    [ -f "$file" ] || { echo "$file cannot be downloaded, or is not the file it has to be" >&2; exit 1; }
    tar xf "$file"; rm "$file"
}
gnu() { get "$2" "$3" "https://ftp.gnu.org/gnu/$1" "https://ftpmirror.gnu.org/$1" "https://mirrors.kernel.org/gnu/$1"; }
gnu binutils binutils-2.34.tar.xz f00b0e8803dc9bab1e2165bd568528135be734df3fabf8d0161828cd56028952
gnu gcc/gcc-9.4.0 gcc-9.4.0.tar.xz c95da32f440378d7751dd95533186f7fc05ceb4fb65eb5b85234e6299eb9838e
gnu gmp gmp-6.3.0.tar.xz a3c2b80201b89e68616f4ad30bc66aee4927c3ce50e33929ca819d5c43538898
gnu mpfr mpfr-4.2.2.tar.xz b67ba0383ef7e8a8563734e2e889ef5ec3c3b898a01d00fa0a6869ad81c6ce01
gnu mpc mpc-1.3.1.tar.gz ab642492f5cf882b74aa0cb730cd410a81edcdbec895183ce930e706c1c759b8
