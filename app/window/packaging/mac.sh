#!/bin/bash
# Builds the app for both kinds of Mac and packs it: packaging/mac.sh <folder for umvc2-naomi.dmg>. Runs on a Mac.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$here/../..
mkdir -p "$1"
out=$(cd "$1" && pwd)
# The oldest macOS there is for Apple's own chips.
export MACOSX_DEPLOYMENT_TARGET=11.0

cd "$root"
target=${CARGO_TARGET_DIR:-target}
for chip in aarch64 x86_64; do
    cargo build --locked --release -p umvc2-naomi --target "$chip-apple-darwin"
done

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
app=$work/disk/umvc2-naomi.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$work/umvc2-naomi.iconset"
lipo -create "$target"/{aarch64,x86_64}-apple-darwin/release/umvc2-naomi -output "$app/Contents/MacOS/umvc2-naomi"
version=$(cargo pkgid -p umvc2-naomi | sed 's/.*[#@]//')
sed -e "s/VERSION/$version/" -e "s/SYSTEM/$MACOSX_DEPLOYMENT_TARGET/" "$here/Info.plist" >"$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
for size in 16 32 128 256; do
    sips -z $size $size "$here/umvc2-naomi.png" --out "$work/umvc2-naomi.iconset/icon_${size}x$size.png" >/dev/null
    sips -z $((2 * size)) $((2 * size)) "$here/umvc2-naomi.png" --out "$work/umvc2-naomi.iconset/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns "$work/umvc2-naomi.iconset" -o "$app/Contents/Resources/umvc2-naomi.icns"
cp ../LICENSE "$app/Contents/Resources/LICENSE.txt"
cp ../NOTICE.md window/assets/fonts/OFL.txt window/assets/fonts/OFL-LiberationMono.txt "$app/Contents/Resources/"
# No one's name is on it. Without any signature at all a Mac with Apple's own chip refuses to run it.
codesign --force --sign - "$app"
codesign --verify --strict --verbose "$app"
ln -s /Applications "$work/disk/Applications"
# Its own guess at the size can be too small. What stays empty is packed to nothing.
size=$(($(du -sm "$work/disk" | cut -f1) + 64))
hdiutil create -volname umvc2-naomi -srcfolder "$work/disk" -size "${size}m" -format UDZO -ov "$out/umvc2-naomi.dmg"
ls -l "$out"
