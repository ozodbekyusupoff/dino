#!/bin/bash
# Builds dist/Dino.dmg for Apple silicon and Intel. Signed for this Mac only: there is no paid Apple certificate yet.
set -e
cd "$(dirname "$0")/.."; V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1) D=${CARGO_TARGET_DIR:-target}
export MACOSX_DEPLOYMENT_TARGET=12.0
for t in aarch64-apple-darwin x86_64-apple-darwin; do cargo build --release --locked --bin dino --target $t; done
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT; A=$W/dmg/Dino.app/Contents; mkdir -p "$A/MacOS" "$A/Resources" dist
lipo -create -output "$A/MacOS/dino" $D/aarch64-apple-darwin/release/dino $D/x86_64-apple-darwin/release/dino
sed "s/@VER@/$V/g" pack/Info.plist > "$A/Info.plist"; printf 'APPL????' > "$A/PkgInfo"; cp pack/dino.icns "$A/Resources/"
codesign -f -s - "$W/dmg/Dino.app"; codesign --verify --strict "$W/dmg/Dino.app"
ln -s /Applications "$W/dmg/Applications"
hdiutil create -quiet -ov -volname Dino -srcfolder "$W/dmg" -format ULMO dist/Dino.dmg; ls -la dist/Dino.dmg
