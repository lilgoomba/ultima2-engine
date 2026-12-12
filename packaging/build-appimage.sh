#!/usr/bin/env bash
# Builds ultima2-engine-<version>-x86_64.AppImage in build/: the release
# binary, SDL2 and its libraries (by linuxdeploy), our icon and .desktop
# file. No game files: the player brings their own (see PLAYING.md). Built
# on Ubuntu 22.04 in CI so the AppImage runs on distributions with glibc
# 2.35 or newer.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -z "${VERSION:-}" ]; then
    VERSION=$(git describe --tags --always --dirty 2>/dev/null || echo 0.1.0-dev)
fi
TARGET_DIR=${CARGO_TARGET_DIR:-target}
cargo build --release --locked -p u2

APPDIR=build/AppDir
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/share/doc/ultima2-engine"
cp LICENSE PLAYING.md CREDITS THIRD_PARTY.md docs/BETA.md "$APPDIR/usr/share/doc/ultima2-engine/"
printf 'Version: %s\nSource: %s\n' "$VERSION" "$(git rev-parse HEAD)" > "$APPDIR/usr/share/doc/ultima2-engine/BUILD-INFO.txt"
# Optional enhanced tiles (original engine-made art, CC BY-SA 4.0). No game data.
if [ -d assets/enhanced ]; then
    mkdir -p "$APPDIR/usr/share/ultima2-engine/enhanced"
    cp -a assets/enhanced/. "$APPDIR/usr/share/ultima2-engine/enhanced/"
fi

# Safety net: nothing that looks like original game data goes in.
bad=$(find "$APPDIR" -type f \( -iname '*.exe' -o -iname '*.bin' -o -iname '*.com' -o -iname '*.drv' -o -iname '*.pat' -o -iname 'EGATILES' -o -iname 'CGATILES' -o -iname 'PLAYER' -o -iname 'MONSTERS' \) -print)
if [ -n "$bad" ]; then
    echo "refusing to package game data:"; echo "$bad"; exit 1
fi

LINUXDEPLOY=${LINUXDEPLOY:-build/linuxdeploy-x86_64.AppImage}
if [ ! -x "$LINUXDEPLOY" ]; then
    curl -fsSL -o "$LINUXDEPLOY" https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
    chmod +x "$LINUXDEPLOY"
fi
# Run the tool's AppImage without FUSE (CI runners, containers).
export APPIMAGE_EXTRACT_AND_RUN=1
export LINUXDEPLOY_OUTPUT_VERSION="$VERSION"
OUT="ultima2-engine-$VERSION-x86_64.AppImage"
LDAI_OUTPUT="$OUT" OUTPUT="$OUT" "$LINUXDEPLOY" --appdir "$APPDIR" \
    --executable "$TARGET_DIR/release/u2" \
    --desktop-file packaging/ultima2-engine.desktop \
    --icon-file packaging/ultima2-engine.png \
    --output appimage
mv "$OUT" build/
echo "built build/$OUT"
