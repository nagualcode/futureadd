#!/bin/bash
# FutureAdd · macOS installer. Jardim Sonoro, 2026.
set -eu
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SRC="${1:-$DIR/FutureAdd.app}"
[ -d "$SRC" ] || { echo "FutureAdd.app is not next to this script."; exit 1; }
DEST=/Applications
[ -w "$DEST" ] || { DEST="${HOME:?}/Applications"; mkdir -p "$DEST"; }
echo "FutureAdd: looking for a nail…"
rm -rf "${DEST:?}/FutureAdd.app"
ditto "$SRC" "$DEST/FutureAdd.app"
# Downloaded, and not notarised by Apple: take the quarantine label off.
xattr -cr "$DEST/FutureAdd.app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f -R "$DEST/FutureAdd.app" || true
pluginkit -a "$DEST/FutureAdd.app/Contents/PlugIns/FutureAddAUv3.appex" || true
pluginkit -e use -i com.jardimsonoro.futureadd.auv3 || true
killall -9 AudioComponentRegistrar 2>/dev/null || true
echo "  -> $DEST/FutureAdd.app"
echo "Hung. Open it once, then restart your DAW: Audio Units, Jardim Sonoro, FutureAdd."
echo "If it looks crooked, that is on purpose."
