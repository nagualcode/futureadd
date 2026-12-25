#!/usr/bin/env bash
# FutureAdd.component (Audio Unit v2) for both kinds of Mac, built on Linux
# without an Apple SDK: clang, lld, our own few declarations, and stubs that
# say only the names of the frameworks. Symbols are found by dyld at load.
#
#   needs: clang lld llvm, rustup targets, pip ziglang (for the libSystem
#   headers and symbol list), cargo-truce 6.3.0 and rcodesign
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
ROOT="$PWD"
OUT="${OUT:-$ROOT/target/au2}"
T="${CARGO_TARGET_DIR:-$ROOT/target}"
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"
IFS=. read -r MA MI PA <<<"$VERSION"
ZIG="$(python3 -c 'import os, ziglang; print(os.path.dirname(ziglang.__file__))')"
LLD="$(command -v ld64.lld || ls /usr/bin/ld64.lld-* | tail -1)"
LIPO="$(command -v llvm-lipo || ls /usr/bin/llvm-lipo-* | tail -1)"
export MACOSX_DEPLOYMENT_TARGET=11.0
SYS="$OUT/sysroot"
rm -rf "$OUT"
mkdir -p "$SYS/usr/lib" "$SYS/System/Library/Frameworks"

stub() { # path, install name
  printf -- "--- !tapi-tbd\ntbd-version: 4\ntargets: [ x86_64-macos, arm64-macos ]\ninstall-name: '%s'\n...\n" "$2" > "$1"
}
# The list as it comes says arm64e where we need arm64.
sed -E -e 's/arm64e\.x1-mac[a-z]*,? ?//g' -e 's/arm64e-macos/arm64-macos/g' -e 's/, *\]/ ]/' "$ZIG/lib/libc/darwin/libSystem.tbd" > "$SYS/usr/lib/libSystem.tbd"
for l in c m; do cp "$SYS/usr/lib/libSystem.tbd" "$SYS/usr/lib/lib$l.tbd"; done
stub "$SYS/usr/lib/libobjc.tbd" /usr/lib/libobjc.A.dylib
stub "$SYS/usr/lib/libiconv.tbd" /usr/lib/libiconv.2.dylib
for f in AppKit:C AudioToolbox:A AVFAudio:A Carbon:A CoreAudio:A CoreFoundation:A CoreGraphics:A CoreMIDI:A CoreText:A CoreVideo:A \
  Foundation:C IOKit:A IOSurface:A Metal:A OpenGL:A QuartzCore:A Security:A ApplicationServices:A CoreServices:A Cocoa:A; do
  n=${f%:*} v=${f#*:}
  mkdir -p "$SYS/System/Library/Frameworks/$n.framework"
  stub "$SYS/System/Library/Frameworks/$n.framework/$n.tbd" "/System/Library/Frameworks/$n.framework/Versions/$v/$n"
done

export SDKROOT="$SYS" TRUCE_AU_PLUGIN_ID=com.jardimsonoro.futureadd
libs=()
for t in aarch64:arm64 x86_64:x86_64; do
  r=${t%:*}-apple-darwin a=${t#*:}
  u=${r//-/_}
  export "CC_$u=clang" "AR_$u=llvm-ar"
  export "CFLAGS_$u=--target=$a-apple-macos11.0 -nostdlibinc -I$ROOT/apple/cross/include -include stddef.h -idirafter $ZIG/lib/libc/include/any-darwin-any -Wno-unused-command-line-argument"
  U=$(tr a-z A-Z <<<"$u")
  export "CARGO_TARGET_${U}_LINKER=$ROOT/apple/cross/clang"
  export "CARGO_TARGET_${U}_RUSTFLAGS=-Clink-arg=--target=$a-apple-macos11.0 -Clink-arg=-mlinker-version=820 -Clink-arg=--ld-path=$LLD -Clink-arg=-isysroot -Clink-arg=$SYS -Clink-arg=-Wl,-undefined,dynamic_lookup -Clink-arg=-Wl,-no_fixup_chains -Clink-arg=-Wl,-install_name,@rpath/FutureAdd"
  cargo rustc --profile dist --lib --crate-type cdylib --locked --target "$r" --no-default-features --features au
  libs+=("$T/$r/dist/libfutureadd.dylib")
done

B="$OUT/FutureAdd.component/Contents"
mkdir -p "$B/MacOS" "$B/Resources/Presets"
"$LIPO" -create "${libs[@]}" -output "$B/MacOS/FutureAdd"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@AUVERSION@/$(( (MA << 16) | (MI << 8) | PA ))/" apple/macOS/AUv2Info.plist > "$B/Info.plist"
cp LICENSE "$B/Resources/"
# With every control written out: a preset that says only what is different
# would leave the rest as the last one had it.
env -u SDKROOT -u TRUCE_AU_PLUGIN_ID cargo run --release --bin futureadd-render --no-default-features -- full "$OUT/full"
(cd "$OUT/full" && find . -name '*.preset') | while read -r p; do
  mkdir -p "$B/Resources/Presets/$(dirname "$p")"
  cargo truce preset convert "$OUT/full/$p" "$B/Resources/Presets/${p%.preset}.trucepreset" >/dev/null </dev/null
done
if command -v rcodesign >/dev/null; then
  rcodesign sign "$OUT/FutureAdd.component" 2>&1 | tail -2
else
  echo "No rcodesign: unsigned, to be signed on a Mac"
fi
echo "Built $OUT/FutureAdd.component"
