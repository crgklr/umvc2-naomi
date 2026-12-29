#!/bin/bash
# Compiles cc1, as and ld: compilers.sh linux|windows|macos SOURCES OUT, two whole paths. In the container (Containerfile), or on a Mac for its own
# kind of processor. For Linux also what does not depend on the system: libgcc.a for the NAOMI, the same for the converters
# (app/engine/src/machine.rs), and GCC's own headers.
set -euo pipefail
system=$1 s=$2 out=$3 jobs=${JOBS:-4} answers=$(cd "$(dirname "$0")" && pwd)/answers.txt
build=x86_64-linux-gnu tool='' exe='' static=-all-static first=''
# GCC 9 is older than today's C and C++ defaults. Everything is linked in, and what nothing uses is left out.
c="-O2 -std=gnu11 -ffunction-sections -fdata-sections -Wno-error=implicit-function-declaration -Wno-error=int-conversion -Wno-error=incompatible-pointer-types"
cxx="-O2 -std=gnu++14 -ffunction-sections -fdata-sections"
link="-static -Wl,--gc-sections" more=''
case $system in
    linux) host=$build ;;
    windows)
        host=x86_64-w64-mingw32 tool=x86_64-w64-mingw32- exe=.exe
        # today's windows.h declares abort, which is a macro of GCC's by then
        for file in $(grep -lE '^# *include <windows\.h>' "$s"/gcc-9.4.0/gcc/*.c); do
            grep -q '^#undef abort' "$file" || sed -i -E 's/^# *include <windows\.h>/#undef abort\n&/' "$file"
        done ;;
    macos)
        case $(uname -m) in
            arm64) host=aarch64-apple-darwin20 ;;
            # GMP's assembly for Intel is not for programs that can be loaded anywhere, and a Mac's all are
            *) host=x86_64-apple-darwin20 gmp="--with-pic --disable-assembly" ;;
        esac
        build=$host static='' link=-Wl,-dead_strip more=--with-system-zlib
        export MACOSX_DEPLOYMENT_TARGET=11.0
        c="$c -Wno-error=implicit-int"
        cxx="$cxx -fbracket-depth=1024"
        # Apple's C++ headers do not bear the macros of GCC's system.h, so they come first. Not in the tests of configure: with a function
        # already declared, those do not find it.
        first="-include algorithm -include functional -include map -include memory -include new -include set -include sstream -include string -include utility -include vector"
        # GCC 9 knows no Mac with Apple's processors as its host: its hooks for precompiled headers are only there for the others
        hooks=$s/gcc-9.4.0/gcc/config/host-darwin.c
        if [ $host = aarch64-apple-darwin20 ] && ! grep -q HOST_HOOKS_INITIALIZER "$hooks"; then
            printf '#include "hosthooks.h"\n#include "hosthooks-def.h"\nconst struct host_hooks host_hooks = HOST_HOOKS_INITIALIZER;\n' >>"$hooks"
        fi ;;
    *) echo "linux, windows or macos" >&2; exit 2 ;;
esac
libs=$s/libs log=$s/o/log
mkdir -p "$out" "$s/o"
quiet() {
    "$@" >>"$log" 2>&1 && return
    tail -"${LINES_OF_LOG:-80}" "$log"
    if [ -e config.log ]; then echo "== config.log"; grep -E "^ld: |error: |Undefined|undefined" config.log | tail -20; fi
    exit 1
}
all() { quiet make -j"$jobs" ${KEEP_GOING:+-k} MAKEINFO=true "$@"; }
in_new() { mkdir -p "$1"; cd "$1"; echo "$1"; }

for lib in gmp-6.3.0 mpfr-4.2.2 mpc-1.3.1; do
    in_new "$s/o/$lib"
    [ $lib = gmp-6.3.0 ] || gmp=
    quiet "$s/$lib/configure" --build=$build --host=$host --prefix="$libs" --disable-shared --enable-static ${gmp:-} --with-gmp="$libs" --with-mpfr="$libs" CFLAGS="-O2 -std=gnu11"
    all; quiet make MAKEINFO=true install
done

in_new "$s/o/binutils"
quiet "$s/binutils-2.34/configure" --build=$build --host=$host --target=sh-elf --prefix="$s/sh-elf" --disable-werror --disable-gdb --disable-nls --disable-plugins \
    --disable-shared --enable-static $more CFLAGS="$c" CXXFLAGS="$cxx" LDFLAGS="$link"
all configure-host
all LDFLAGS="$link $static" all-gas all-ld all-binutils
cp gas/as-new$exe "$out/as$exe"; cp ld/ld-new$exe "$out/ld$exe"
# GCC's configure tries what the assembler and the linker can do, and GCC does without what it could not try. So it gets some that run here.
if [ "$system" != windows ]; then
    quiet make MAKEINFO=true install-gas install-ld install-binutils
    export PATH=$s/sh-elf/bin:$PATH
else
    in_new "$s/o/tools"
    quiet "$s/binutils-2.34/configure" --target=sh-elf --prefix="$s/tools" --disable-werror --disable-gdb --disable-nls --disable-plugins CFLAGS="$c" CXXFLAGS="$cxx"
    all all-gas all-ld all-binutils; quiet make MAKEINFO=true install-gas install-ld install-binutils
    for tool_here in as ld nm objdump readelf; do export "gcc_cv_$tool_here=$s/tools/bin/sh-elf-$tool_here"; done
fi

in_new "$s/o/gcc"
# The settings of the toolchain, with m4-single besides, which has the numbers with 64 bits that the converters need. The last lines only leave out what is not used.
quiet "$s/gcc-9.4.0/configure" --build=$build --host=$host --target=sh-elf --prefix="$s/sh-elf" --without-headers --with-newlib --enable-languages=c \
    --disable-libssp --disable-tls --disable-nls --with-multilib-list=m4-single-only,m4-single --with-endian=little --with-cpu=m4-single-only \
    --disable-plugin --disable-lto --disable-bootstrap --disable-shared --disable-win32-registry --without-isl --without-zstd $more \
    --with-gmp="$libs" --with-mpfr="$libs" --with-mpc="$libs" \
    CFLAGS="$c" CXXFLAGS="$cxx" LDFLAGS="$link" CFLAGS_FOR_BUILD="-O2 -std=gnu11" CXXFLAGS_FOR_BUILD="-O2 -std=gnu++14"
all configure-host
# Where GCC takes the assembler or the linker for another one, it writes something else.
LC_ALL=C grep -E '^#define (HAVE_(AS|COMDAT|GAS|GNU|INITFINI|LD)_|DEFAULT_)' gcc/auto-host.h | LC_ALL=C sort | diff "$answers" -
if [ "$system" = linux ]; then
    all all-gcc
else    # the rest of it would run the compiler for the SH-4, which is not one for this computer
    all all-gcc TARGET-gcc=cc1$exe ${first:+CXXFLAGS="$cxx $first"}
fi
cp gcc/cc1$exe "$out/"
if [ "$system" = linux ]; then
    all all-target-libgcc
    cp sh-elf/libgcc/libgcc.a "$out/libgcc.a"; cp sh-elf/m4-single/libgcc/libgcc.a "$out/libgcc-converters.a"
    sh-elf-strip -g "$out"/*.a
    mkdir -p "$out/include"; cp gcc/include/{stdarg,stdbool,stddef,stdint-gcc,stdint}.h gcc/include-fixed/limits.h "$out/include/"
fi
for program in cc1 as ld; do
    ${tool}strip "$out/$program$exe"
    # an Apple processor runs nothing without a signature, and strip has taken the linker's
    if [ "$system" = macos ]; then codesign --force --sign - "$out/$program"; fi
    file "$out/$program$exe"
done
ls -l "$out"
