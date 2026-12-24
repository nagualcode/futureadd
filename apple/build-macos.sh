#!/usr/bin/env bash
# FutureAdd.app (the player) with FutureAddAUv3.appex inside it (the plug-in).
#
#   ./apple/build-macos.sh [--install]
#   ARCHS="arm64 x86_64" ./apple/build-macos.sh       both kinds of Mac
#   SIGNING_IDENTITY="Developer ID Application: ..." ./apple/build-macos.sh
#
# The Command Line Tools are enough; Xcode is not needed.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
ROOT="$PWD"
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"
BUILD="${BUILD_NUMBER:-1}"
IFS=. read -r MA MI PA <<<"$VERSION"
AUVERSION=$(( (MA << 16) | (MI << 8) | PA ))
ARCHS="${ARCHS:-arm64}"
IDENTITY="${SIGNING_IDENTITY:--}"
MIN=13.0
SDK="$(xcrun --show-sdk-path --sdk macosx)"
OUT="$ROOT/target/apple"
APP="$OUT/FutureAdd.app"
APPEX="$APP/Contents/PlugIns/FutureAddAUv3.appex"
export MACOSX_DEPLOYMENT_TARGET=$MIN
rm -rf "$APP" "$OUT/parts"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APPEX/Contents/MacOS" "$OUT/parts"

apps=() exts=()
for arch in $ARCHS; do
  case $arch in arm64) triple=aarch64-apple-darwin ;; x86_64) triple=x86_64-apple-darwin ;; esac
  echo "==> $arch: the sound and the picture (Rust)"
  cargo build --profile dist --lib --locked --target "$triple" --no-default-features --features au
  # Linked in, not beside: one file to sign, nothing to find at run time.
  lib="$ROOT/target/$triple/dist/libfutureadd.a"
  common=(-O -sdk "$SDK" -target "$arch-apple-macos$MIN" -import-objc-header apple/Shared/CBridge/FutureAddShim.h
    -Xlinker -force_load -Xlinker "$lib" -Xlinker -dead_strip -lc++ -lobjc
    -framework AppKit -framework Foundation -framework AVFoundation -framework AudioToolbox -framework CoreAudio
    -framework CoreAudioKit -framework CoreMIDI -framework Metal -framework QuartzCore -framework CoreGraphics
    -framework CoreText -framework CoreFoundation -framework CoreVideo -framework IOKit -framework Carbon -framework Security -framework OpenGL)
  shared=(apple/Shared/FutureAddAudioUnit.swift apple/Shared/FutureAddAUViewController.swift)
  echo "==> $arch: the player"
  swiftc "${common[@]}" -framework SwiftUI -o "$OUT/parts/app-$arch" \
    "${shared[@]}" apple/Shared/FutureAddIO.swift apple/macOS/AudioDevices.swift apple/macOS/FutureAddApp.swift -parse-as-library
  echo "==> $arch: the plug-in"
  swiftc "${common[@]}" -parse-as-library -application-extension -Xlinker -e -Xlinker _NSExtensionMain \
    -o "$OUT/parts/ext-$arch" "${shared[@]}"
  apps+=("$OUT/parts/app-$arch") exts+=("$OUT/parts/ext-$arch")
done
lipo -create "${apps[@]}" -output "$APP/Contents/MacOS/FutureAdd"
lipo -create "${exts[@]}" -output "$APPEX/Contents/MacOS/FutureAddAUv3"
strip -x "$APP/Contents/MacOS/FutureAdd" "$APPEX/Contents/MacOS/FutureAddAUv3" 2>/dev/null || true

stamp() { sed -e "s/@VERSION@/$VERSION/" -e "s/@BUILD@/$BUILD/" -e "s/@AUVERSION@/$AUVERSION/" "$1" > "$2"; plutil -lint "$2"; }
stamp apple/macOS/AppInfo.plist "$APP/Contents/Info.plist"
stamp apple/macOS/AUv3Info.plist "$APPEX/Contents/Info.plist"
cp apple/macOS/FutureAdd.icns LICENSE "$APP/Contents/Resources/"

echo "==> signing as: $IDENTITY"
# The sandbox is not optional: an extension without it is not loaded.
opts=(--force --sign "$IDENTITY")
[ "$IDENTITY" = "-" ] || opts+=(--options runtime --timestamp)
codesign "${opts[@]}" --entitlements apple/macOS/FutureAddAUv3.entitlements "$APPEX"
codesign "${opts[@]}" --entitlements apple/macOS/FutureAdd.entitlements "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"
echo "Built $APP"

if [ "${1:-}" = "--install" ]; then
  bash install.sh "$APP"
fi
