#!/bin/bash
# Launches the app once per screen in demo mode and screenshots it.
# Usage: screenshots.sh <simulator-udid>
set -euo pipefail
cd "$(dirname "$0")/.."

UDID="$1"
BID=com.r914studio.unidown
APP=build/dd/Build/Products/Debug-iphonesimulator/UniDown.app
OUT=build/screenshots
rm -rf "$OUT" && mkdir -p "$OUT"

xcrun simctl boot "$UDID" 2>/dev/null || true
xcrun simctl bootstatus "$UDID" -b
xcrun simctl install "$UDID" "$APP"
xcrun simctl status_bar "$UDID" override --time 9:41 --batteryState charged --batteryLevel 100 --wifiBars 3 || true

shoot() {
    local name="$1"; shift
    xcrun simctl terminate "$UDID" "$BID" 2>/dev/null || true
    xcrun simctl launch "$UDID" "$BID" -AppDemo "$@" >/dev/null
    sleep 5
    xcrun simctl io "$UDID" screenshot "$OUT/$name.png" >/dev/null
    echo "captured $name"
}

# Landscape is the main orientation: the demo lays the UI out at landscape size
# rotated 90°, and the PNGs are rotated back below.
for screen in home loading results mixed downloading error; do
    shoot "landscape-$screen" -AppScreen "$screen" -AppLandscape
done
for screen in home results mixed; do
    shoot "portrait-$screen" -AppScreen "$screen"
done
xcrun simctl terminate "$UDID" "$BID" 2>/dev/null || true

python3 - "$OUT" <<'EOF'
import pathlib, sys
from PIL import Image
for p in pathlib.Path(sys.argv[1]).glob("landscape-*.png"):
    Image.open(p).rotate(90, expand=True).save(p)
EOF
ls -la "$OUT"
