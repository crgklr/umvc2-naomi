# What is in umvc2-naomi

umvc2-naomi is under the [GNU AGPL version 3](LICENSE). It contains, or was made with:

| What | By | License |
|---|---|---|
| [UMVC2](https://github.com/djultra64/UMVC2), compiled for the NAOMI | djultra64 | AGPL-3.0 |
| [mvc2-naomi-dc](https://github.com/gibletto/mvc2-naomi-dc), the decompilation of Marvel vs. Capcom 2 | gibletto and contributors | AGPL-3.0 |
| GCC 9.4.0: its C compiler and libgcc | Free Software Foundation | GPL-3.0 or later; libgcc with the GCC Runtime Library Exception |
| GNU Binutils 2.34: its assembler and linker | Free Software Foundation | GPL-3.0 or later |
| GMP 6.3.0, MPFR 4.2.2 and MPC 1.3.1, inside GCC | Free Software Foundation and others | LGPL-3.0 or later |
| How the cartridge of Marvel vs. Capcom 2 packs its files, from [MAME](https://github.com/mamedev/mame)'s `naomim1.cpp` | Olivier Galibert | BSD-3-Clause |
| [winit](https://github.com/rust-windowing/winit) 0.30.13, with the changes in [app/vendor](app/vendor/README.md) | The winit contributors | Apache-2.0 |
| [Slint](https://slint.dev), which draws the window | SixtyFPS GmbH | GPL-3.0 |
| Archivo, the typeface | The Archivo Project Authors | [OFL-1.1](app/window/assets/fonts/OFL.txt) |
| Liberation Mono, the typeface of file names | Red Hat and others | [OFL-1.1](app/window/assets/fonts/OFL-LiberationMono.txt) |
| The other Rust libraries in [Cargo.lock](app/Cargo.lock) | Their authors | MIT, Apache-2.0, BSD, ISC, Zlib and similar |

`toolchain/sources.sh` has the addresses and checksums of the sources of GCC, Binutils, GMP, MPFR and MPC. `toolchain/compilers.sh` builds the very
programs that are in the app from them; it makes two small changes to GCC, one for Windows and one for Macs with Apple's processors. All of the app's own
source is in this repository.

## BSD-3-Clause, for what comes from MAME

Copyright Olivier Galibert

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE
GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
