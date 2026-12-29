#!/bin/bash
# Makes dist/ggsvg-macos.dmg, for Apple silicon and Intel, from release builds for both.
# Usage: packaging/macos.sh VERSION
set -euo pipefail
cd "$(dirname "$0")/.."
version=$1
work=$(mktemp -d)
app=$work/dmg/ggsvg.app
mkdir -p dist "$app/Contents/MacOS" "$app/Contents/Resources" "$work/ggsvg.iconset"

lipo -create -output "$app/Contents/MacOS/ggsvg" \
  target/aarch64-apple-darwin/release/ggsvg target/x86_64-apple-darwin/release/ggsvg
sed "s/VERSION/$version/" packaging/Info.plist > "$app/Contents/Info.plist"
cp LICENSE crates/ggsvg-app/assets/Inter-LICENSE.txt "$app/Contents/Resources/"

for size in 16 32 128 256 512; do
  sips -z $size $size packaging/icon.png --out "$work/ggsvg.iconset/icon_${size}x${size}.png" > /dev/null
  sips -z $((size * 2)) $((size * 2)) packaging/icon.png --out "$work/ggsvg.iconset/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns -o "$app/Contents/Resources/ggsvg.icns" "$work/ggsvg.iconset"

# Without an Apple Developer account, "-" signs without an identity. Apple silicon needs at least that.
codesign --force --sign - "$app"
codesign --verify --strict "$app"
plutil -lint "$app/Contents/Info.plist"

ln -s /Applications "$work/dmg/Applications"
hdiutil create -volname ggsvg -srcfolder "$work/dmg" -format UDZO -ov dist/ggsvg-macos.dmg
