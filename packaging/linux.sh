#!/bin/bash
# Makes dist/ggsvg-linux-x86_64.{AppImage,tar.gz} from target/release/ggsvg.
set -euo pipefail
cd "$(dirname "$0")/.."
name=ggsvg-linux-x86_64
work=$(mktemp -d)
mkdir -p dist

folder=$work/$name
mkdir "$folder"
cp target/release/ggsvg packaging/ggsvg.desktop LICENSE README.md "$folder/"
cp packaging/icon.png "$folder/ggsvg.png"
cp crates/ggsvg-app/assets/Inter-LICENSE.txt "$folder/"
tar -czf "dist/$name.tar.gz" -C "$work" "$name"

app=$work/ggsvg.AppDir
mkdir -p "$app/usr/bin" "$app/usr/share/licenses/ggsvg"
cp target/release/ggsvg "$app/usr/bin/"
ln -s usr/bin/ggsvg "$app/AppRun"
cp packaging/ggsvg.desktop "$app/"
cp crates/ggsvg-app/assets/icon.png "$app/ggsvg.png"
cp LICENSE crates/ggsvg-app/assets/Inter-LICENSE.txt "$app/usr/share/licenses/ggsvg/"

tool=$work/appimagetool
curl -fsSL -o "$tool" https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
echo "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0  $tool" | sha256sum --check --quiet
chmod +x "$tool"
# Build machines often can't mount AppImages, so unpack the tool instead.
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tool" --no-appstream "$app" "dist/$name.AppImage"
