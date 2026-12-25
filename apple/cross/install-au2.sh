#!/bin/bash
# FutureAdd · Audio Unit v2 installer for macOS. Jardim Sonoro, 2026.
set -eu
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SRC="$DIR/FutureAdd.component"
[ -d "$SRC" ] || { echo "FutureAdd.component is not next to this script."; exit 1; }
DEST="${HOME:?}/Library/Audio/Plug-Ins/Components"
echo "FutureAdd: looking for a nail…"
mkdir -p "$DEST"
rm -rf "${DEST:?}/FutureAdd.component"
ditto "$SRC" "$DEST/FutureAdd.component"
# Downloaded, and not notarised by Apple: take the quarantine label off,
# and sign it again as something made here.
xattr -cr "$DEST/FutureAdd.component"
codesign --force --sign - "$DEST/FutureAdd.component"
killall -9 AudioComponentRegistrar 2>/dev/null || true
echo "  -> $DEST/FutureAdd.component"
# FutureAdd 0.1.0 was another plug-in with the same code for the DAW.
V="$(defaults read "$SRC/Contents/Info" CFBundleShortVersionString 2>/dev/null || echo "?")"
for app in "/Applications/FutureAdd.app" "$HOME/Applications/FutureAdd.app"; do
  [ -d "$app" ] || continue
  had="$(defaults read "$app/Contents/Info" CFBundleShortVersionString 2>/dev/null || echo "?")"
  [ "$had" = "$V" ] && continue
  echo
  echo "One thing: FutureAdd $had, the app, is still in $app."
  echo "It is another plug-in with the same code, and your DAW may open that one instead."
  echo "Move it to the Trash, unless you want it back."
  echo
done
echo "Asking macOS what it thinks of it. This takes a minute."
if auval -v aufx FtAd JdSn > "$DIR/auval.txt" 2>&1; then
  echo "It passed. Restart your DAW: Audio Units, Jardim Sonoro, FutureAdd."
else
  echo "It did not pass. What it said is in auval.txt, next to this script:"
  tail -15 "$DIR/auval.txt"
fi
