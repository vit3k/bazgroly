#!/bin/bash
# Buduje target/Bazgroły.app dla tego Maca. Bez podpisu Apple, więc nie do rozsyłania.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release
wersja=$(cargo pkgid | sed 's/.*[#@]//')
paczka="target/Bazgroły.app"

rm -rf "$paczka"
mkdir -p "$paczka/Contents/MacOS" "$paczka/Contents/Resources"
cp target/release/bazgroly "$paczka/Contents/MacOS/"
cp assets/ikona.icns "$paczka/Contents/Resources/"
sed "s/WERSJA/$wersja/" macos/Info.plist > "$paczka/Contents/Info.plist"
codesign --force --sign - "$paczka"

echo "Gotowe: $paczka"
