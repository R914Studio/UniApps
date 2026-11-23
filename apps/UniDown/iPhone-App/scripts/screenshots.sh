#!/bin/bash
# Launches the app once per screen in demo mode and screenshots it.
# Usage: screenshots.sh <simulator-udid>
set -euo pipefail
cd "$(dirname "$0")/.."

UDID="$1"
BID=com.r914studio.unidown.iphone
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

# Portrait only.
for screen in home loading results mixed downloading error; do
    shoot "$screen" -AppScreen "$screen"
done
xcrun simctl terminate "$UDID" "$BID" 2>/dev/null || true

ls -la "$OUT"
