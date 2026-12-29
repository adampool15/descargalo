#!/bin/sh
# Crea Descargalo.app (Apple Silicon e Intel) y el .dmg. Se ejecuta en macOS.
set -e
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' app/Cargo.toml)
rustup target add aarch64-apple-darwin x86_64-apple-darwin
for t in aarch64-apple-darwin x86_64-apple-darwin; do
  (cd app && MACOSX_DEPLOYMENT_TARGET=11.0 cargo build --release --target $t)
done
APP=dist/Descargalo.app
rm -rf dist && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" dist/icon.iconset
lipo -create app/target/aarch64-apple-darwin/release/descargalo app/target/x86_64-apple-darwin/release/descargalo \
  -output "$APP/Contents/MacOS/descargalo"
sed "s/VERSION/$VERSION/g" mac/Info.plist > "$APP/Contents/Info.plist"
for s in 16 32 128 256 512; do
  sips -z $s $s extension/icon128.png --out dist/icon.iconset/icon_${s}x${s}.png >/dev/null
done
iconutil -c icns dist/icon.iconset -o "$APP/Contents/Resources/descargalo.icns"
rm -rf dist/icon.iconset
cp LICENSE NOTICE "$APP/Contents/Resources/"
# Firma local (no notarizada): suficiente para abrirla con clic derecho > Abrir.
codesign --force --deep --sign - "$APP"
mkdir dist/dmg && cp -R "$APP" dist/dmg/ && ln -s /Applications dist/dmg/Applications
hdiutil create -volname Descargalo -srcfolder dist/dmg -ov -format UDZO dist/Descargalo-macOS.dmg >/dev/null
rm -rf dist/dmg
