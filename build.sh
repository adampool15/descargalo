#!/bin/sh
# Compila en Linux el instalador de Windows y el zip de la extensión.
# Requiere: rustup target add x86_64-pc-windows-gnu, mingw-w64, nsis y zip.
set -e
cd "$(dirname "$0")"
mkdir -p dist
(cd app && cargo build --release --target x86_64-pc-windows-gnu)
(cd installer && makensis -V2 setup.nsi)
mv installer/Descargalo-Setup.exe dist/
(cd extension && rm -f ../dist/Descargalo-Extension.zip && zip -qr ../dist/Descargalo-Extension.zip .)
zip -qj dist/Descargalo-Extension.zip LICENSE NOTICE
echo "Listo: dist/"
