#!/bin/bash
# Xcode build phase: put the Python runtime, UNIDOWN's engine and its packages
# into the app bundle. Adapted from Python.xcframework/build/utils.sh (BeeWare),
# with ad-hoc signing so unsigned CI builds work (Sideloadly re-signs everything).
set -euo pipefail

XCF="$PROJECT_DIR/Python.xcframework"
APP="$CODESIGNING_FOLDER_PATH"
REPO="$PROJECT_DIR/.."
PACKAGES="$PROJECT_DIR/build/app_packages"

if [ ! -d "$XCF" ] || [ ! -d "$PACKAGES" ]; then
    echo "error: Python runtime missing. Run iPhone-App/scripts/fetch_python.sh first."
    exit 1
fi

case "$EFFECTIVE_PLATFORM_NAME" in
    -iphonesimulator)
        if [ -d "$XCF/ios-arm64-simulator" ]; then SLICE=ios-arm64-simulator; else SLICE=ios-arm64_x86_64-simulator; fi ;;
    -iphoneos) SLICE=ios-arm64 ;;
    *) echo "error: unsupported platform $EFFECTIVE_PLATFORM_NAME"; exit 1 ;;
esac
ARCH="${ARCHS%% *}"
SIGN_ID="${EXPANDED_CODE_SIGN_IDENTITY:-}"
[ -n "$SIGN_ID" ] || SIGN_ID="-"

# --- 1. Standard library (minus tests, GUI and dev tools to keep the app small) ---
echo "Installing Python standard library ($SLICE, $ARCH)"
mkdir -p "$APP/python/lib"
EXCLUDES=(
    --exclude 'libpython*.dylib'
    --exclude '/python3.*/test/' --exclude '/python3.*/idlelib/' --exclude '/python3.*/tkinter/'
    --exclude '/python3.*/turtledemo/' --exclude '/python3.*/turtle.py' --exclude '/python3.*/ensurepip/'
    --exclude '/python3.*/pydoc_data/' --exclude '/python3.*/__phello__/' --exclude '/python3.*/site-packages/'
    --exclude '__pycache__/'
)
rsync -a --delete "${EXCLUDES[@]}" "$XCF/lib/" "$APP/python/lib/"
rsync -a "${EXCLUDES[@]}" \
    --exclude '_test*.so' --exclude '_xxtestfuzz*' --exclude '_ctypes_test*' --exclude 'xxsubtype*' \
    "$XCF/$SLICE/lib-$ARCH/" "$APP/python/lib/"
PYTHON_VER=$(ls -1 "$APP/python/lib" | grep -E '^python3\.[0-9]+$')

# --- 2. UNIDOWN engine: the PC app's extractors (single source of truth) + the bridge ---
echo "Installing UNIDOWN engine"
rm -rf "$APP/app"
mkdir -p "$APP/app/app"
cp "$REPO/Web-App/app/__init__.py" "$REPO/Web-App/app/extractors.py" "$REPO/Web-App/app/web_media.py" "$APP/app/app/"
cp "$PROJECT_DIR/python/unidown_bridge.py" "$APP/app/"

# --- 3. Pure-Python packages (yt-dlp, gallery-dl, httpx, requests, ...) ---
echo "Installing app packages"
rsync -a --delete --exclude '__pycache__/' --exclude 'bin/' "$PACKAGES/" "$APP/app_packages/"

# --- 4. Pre-compile bytecode so the iPhone doesn't compile yt-dlp on every launch ---
HOST_PY=$(command -v "${PYTHON_VER}" || true)
if [ -n "$HOST_PY" ]; then
    echo "Pre-compiling bytecode with $HOST_PY"
    "$HOST_PY" -m compileall -q -j 0 --invalidation-mode unchecked-hash \
        "$APP/python/lib/$PYTHON_VER" "$APP/app" "$APP/app_packages" >/dev/null || true
else
    echo "warning: $PYTHON_VER not found on the build machine; skipping bytecode pre-compilation"
fi

# --- 5. Binary modules must live in Frameworks/ as signed frameworks on iOS ---
install_dylib() {
    local base="$1" full_ext="$2"
    local ext module_path module_name relative_ext python_ext full_module_name bundle_id folder
    ext=$(basename "$full_ext")
    module_path=$(dirname "$full_ext")
    module_name=$(echo "$ext" | cut -d "." -f 1)
    relative_ext=${full_ext#$APP/}
    python_ext=${relative_ext/$base/}
    full_module_name=$(echo "$python_ext" | cut -d "." -f 1 | tr "/" ".")
    bundle_id=$(echo "$PRODUCT_BUNDLE_IDENTIFIER.$full_module_name" | tr "_" "-")
    folder="Frameworks/$full_module_name.framework"

    if [ ! -d "$APP/$folder" ]; then
        mkdir -p "$APP/$folder"
        cp "$XCF/build/$PLATFORM_FAMILY_NAME-dylib-Info-template.plist" "$APP/$folder/Info.plist"
        plutil -replace CFBundleExecutable -string "$full_module_name" "$APP/$folder/Info.plist"
        plutil -replace CFBundleIdentifier -string "$bundle_id" "$APP/$folder/Info.plist"
    fi
    mv "$full_ext" "$APP/$folder/$full_module_name"
    echo "$folder/$full_module_name" > "${full_ext%.so}.fwork"
    echo "${relative_ext%.so}.fwork" > "$APP/$folder/$full_module_name.origin"
    if [ -e "$module_path/$module_name.xcprivacy" ]; then
        mv "$module_path/$module_name.xcprivacy" "$APP/$folder/PrivacyInfo.xcprivacy"
    fi
    /usr/bin/codesign --force --sign "$SIGN_ID" ${OTHER_CODE_SIGN_FLAGS:-} -o runtime --timestamp=none \
        --preserve-metadata=identifier,entitlements,flags --generate-entitlement-der "$APP/$folder"
}

process_dylibs() {
    local lib_path="$1"
    find "$APP/$lib_path" -name "*.so" | while read -r full_ext; do
        install_dylib "$lib_path/" "$full_ext"
    done
}

echo "Converting binary modules to frameworks (signing as $SIGN_ID)"
process_dylibs "python/lib/$PYTHON_VER/lib-dynload"
process_dylibs "app_packages"
echo "Python runtime installed: $(du -sh "$APP/python" | cut -f1) stdlib, $(du -sh "$APP/app_packages" | cut -f1) packages"
