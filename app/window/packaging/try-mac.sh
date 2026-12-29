#!/bin/bash
# Installs and starts the packed app on a Mac nobody uses, and takes a picture: packaging/try-mac.sh umvc2-naomi.dmg <folder for the picture>.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$2"
disk=$(mktemp -d) app=/Applications/umvc2-naomi.app
hdiutil attach -nobrowse -mountpoint "$disk" "$1"
cp -R "$disk/umvc2-naomi.app" /Applications/
hdiutil detach "$disk"
codesign --verify --strict "$app"
lipo -archs "$app/Contents/MacOS/umvc2-naomi"
open --stdout "$2/said.txt" --stderr "$2/said.txt" "$app"
sleep 20
cat "$2/said.txt"
screencapture -x "$2/window.png"
pgrep -x umvc2-naomi
ps -o rss=,command= -p "$(pgrep -x umvc2-naomi)"
sips -s format bmp "$2/window.png" --out "$disk/window.bmp" >/dev/null
python3 "$here/drawn.py" "$disk/window.bmp"
killall umvc2-naomi
