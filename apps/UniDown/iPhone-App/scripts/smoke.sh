#!/bin/bash
# Runs real extractions + downloads inside the simulator app (-AppSmoke) and prints the report.
# Usage: smoke.sh <simulator-udid>
set -euo pipefail
cd "$(dirname "$0")/.."

UDID="$1"
BID=com.r914studio.unidown.iphone
xcrun simctl terminate "$UDID" "$BID" 2>/dev/null || true
CONTAINER=$(xcrun simctl get_app_container "$UDID" "$BID" data)
REPORT="$CONTAINER/Documents/smoke.json"
rm -f "$REPORT"
xcrun simctl launch "$UDID" "$BID" -AppSmoke >/dev/null

for _ in $(seq 1 90); do
    if [ -f "$REPORT" ] && grep -q '"finished" : true' "$REPORT"; then break; fi
    sleep 5
done
xcrun simctl terminate "$UDID" "$BID" 2>/dev/null || true

if [ ! -f "$REPORT" ]; then
    echo "No smoke report was written"
    exit 1
fi
cp "$REPORT" build/smoke.json
python3 - build/smoke.json <<'EOF'
import json, sys
r = json.load(open(sys.argv[1]))
print("selftest:", r.get("selftest"))
failed = 0
for e in r.get("results", []):
    ok = e.get("ok")
    failed += not ok
    print(("PASS" if ok else "FAIL"), e["url"], f'({e.get("seconds")}s)')
    for k in ("platform", "title", "items", "download", "error"):
        if e.get(k):
            print(f"    {k}: {e[k]}")
if not r.get("finished"):
    print("Smoke test did not finish in time")
    failed += 1
if failed:
    print("\n--- engine log ---")
    print(r.get("logs", "")[-6000:])
sys.exit(1 if failed else 0)
EOF
