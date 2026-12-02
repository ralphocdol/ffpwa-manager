#!/usr/bin/env bash
# Builds the AppImage. Downloads linuxdeploy and its GTK plugin into ./tools on first run.
#   ./packaging/build-appimage.sh                 build
#   ./packaging/build-appimage.sh --update-tools  re-download the tools first
set -euo pipefail
cd "$(dirname "$0")/.."

ID=io.github.ralphocdol.ffpwamanager
BIN=ffpwa-manager
TOOLS="$PWD/tools"

LINUXDEPLOY_URL=https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
GTK_PLUGIN_URL=https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh

# Build requirements
missing=()
for cmd in cargo curl patchelf glib-compile-schemas; do
  command -v "$cmd" >/dev/null 2>&1 || missing+=("$cmd")
done
if [ "${#missing[@]}" -gt 0 ]; then
  echo "Missing commands: ${missing[*]}" >&2
  exit 1
fi

# Tools
if [ "${1:-}" = "--update-tools" ]; then
  rm -f "$TOOLS/linuxdeploy-x86_64.AppImage" "$TOOLS/linuxdeploy-plugin-gtk.sh"
fi

fetch() { # fetch <url> <file name>
  [ -x "$TOOLS/$2" ] && return 0
  echo "Downloading $2"
  mkdir -p "$TOOLS"
  curl -fL --retry 3 -o "$TOOLS/$2.part" "$1"
  chmod +x "$TOOLS/$2.part"
  mv "$TOOLS/$2.part" "$TOOLS/$2"
}

fetch "$LINUXDEPLOY_URL" linuxdeploy-x86_64.AppImage
fetch "$GTK_PLUGIN_URL" linuxdeploy-plugin-gtk.sh

# linuxdeploy finds "--plugin gtk" through PATH
export PATH="$TOOLS:$PATH" DEPLOY_GTK_VERSION=4 NO_STRIP=1

VERSION="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
mkdir -p build
sed "s/@VERSION@/$VERSION/" "packaging/$ID.desktop" > "build/$ID.desktop"
sed "s/@VERSION@/$VERSION/" "packaging/$ID.metainfo.xml" > "build/$ID.metainfo.xml"

cargo build --release
rm -rf build/AppDir

"$TOOLS/linuxdeploy-x86_64.AppImage" \
  --appdir build/AppDir \
  --executable "target/release/$BIN" \
  --desktop-file "build/$ID.desktop" \
  --icon-file "packaging/$ID.svg" \
  --plugin gtk

# The plugin forces GTK_THEME, and libadwaita then skips its own stylesheet
sed -i '/export GTK_THEME/d' build/AppDir/apprun-hooks/linuxdeploy-plugin-gtk.sh

install -Dm644 "build/$ID.metainfo.xml" "build/AppDir/usr/share/metainfo/$ID.metainfo.xml"
export LINUXDEPLOY_OUTPUT_VERSION="$VERSION"

"$TOOLS/linuxdeploy-x86_64.AppImage" --appdir build/AppDir --output appimage