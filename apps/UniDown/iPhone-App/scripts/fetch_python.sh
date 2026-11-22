#!/bin/bash
# Downloads the iOS Python runtime (BeeWare Python-Apple-support) and installs
# UNIDOWN's pure-Python dependencies into iPhone-App/build/app_packages.
# Needs a host Python 3.14 (only used to run pip / compile bytecode).
set -euo pipefail
cd "$(dirname "$0")/.."

PY_VER=3.14
PY_BUILD=b14
HOST_PY=${HOST_PY:-python3}

if [ ! -d Python.xcframework ]; then
    echo "Downloading Python $PY_VER ($PY_BUILD) for iOS"
    tmp=$(mktemp -d)
    curl -fsSL -o "$tmp/python.tar.gz" \
        "https://github.com/beeware/Python-Apple-support/releases/download/${PY_VER}-${PY_BUILD}/Python-${PY_VER}-iOS-support.${PY_BUILD}.tar.gz"
    tar -xzf "$tmp/python.tar.gz" -C "$tmp"
    mv "$tmp/Python.xcframework" Python.xcframework
    rm -rf "$tmp"
fi

echo "Installing pure-Python packages for iOS"
rm -rf build/app_packages
mkdir -p build/app_packages
pip_ios() {
    "$HOST_PY" -m pip install --disable-pip-version-check --quiet \
        --target build/app_packages --no-deps \
        --only-binary=:all: --platform any --implementation py --abi none --python-version "$PY_VER" "$@"
}
pip_ios -r python/requirements-ios.txt

# yt-dlp pins the matching version of its JavaScript challenge-solver scripts.
EJS=$(grep -h '^Requires-Dist: yt-dlp-ejs' build/app_packages/yt_dlp-*.dist-info/METADATA \
      | sed -E 's/^Requires-Dist: yt-dlp-ejs *([^;]*).*/\1/' | tr -d ' ' | head -1)
echo "yt-dlp-ejs${EJS:- (latest)}"
pip_ios "yt-dlp-ejs${EJS}"
rm -rf build/app_packages/bin

ls build/app_packages | grep -E 'dist-info$' | sed 's/.dist-info$//'
