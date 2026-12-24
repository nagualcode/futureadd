#!/bin/bash
set -eu
for d in /Applications "${HOME:?}/Applications"; do
  if [ -d "$d/FutureAdd.app" ]; then
    pluginkit -r "$d/FutureAdd.app/Contents/PlugIns/FutureAddAUv3.appex" 2>/dev/null || true
    rm -rf "${d:?}/FutureAdd.app"
    echo "  -> taken down from $d"
  fi
done
killall -9 AudioComponentRegistrar 2>/dev/null || true
echo "FutureAdd: there is a pale rectangle on the wall where it was."
