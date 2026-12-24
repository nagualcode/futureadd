#!/usr/bin/env bash
# After build-macos.sh: the audio unit in this process, awkward hosts included.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
arch="$(uname -m)"
triple=aarch64-apple-darwin; [ "$arch" = arm64 ] || triple=x86_64-apple-darwin
swiftc -O -D INSIDE -target "$arch-apple-macos13.0" -import-objc-header apple/Shared/CBridge/FutureAddShim.h \
  -Xlinker -force_load -Xlinker "target/$triple/dist/libfutureadd.a" -lc++ -lobjc \
  -framework AppKit -framework AVFoundation -framework AudioToolbox -framework CoreAudioKit -framework Metal -framework QuartzCore \
  -framework CoreVideo -framework IOKit -framework Carbon -framework Security -framework OpenGL \
  -o target/apple/host-in apple/Shared/FutureAddAudioUnit.swift apple/Tests/main.swift 2>&1 | grep -v warning || true
target/apple/host-in in
swiftc -O -o target/apple/host-out apple/Tests/main.swift
echo "Installed? target/apple/host-out out"
