#!/usr/bin/env bash
# Builds Turtle64.app and a .dmg from already-built release binaries.
# Usage: packaging/macos/build-dmg.sh <version> <target-triple> <output.dmg>
set -euo pipefail

VERSION="$1"
SHORT_VERSION="$(printf '%s' "$VERSION" | cut -d. -f1-3)"
TARGET="$2"
OUT="$3"
BIN_DIR="target/${TARGET}/release"
APP="dist/Turtle64.app"

rm -rf dist && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN_DIR/turtle64" "$BIN_DIR/turtle64-cli" "$APP/Contents/MacOS/"

ICONSET="dist/turtle64.iconset"
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  cp "assets/icons/turtle64_${s}.png" "$ICONSET/icon_${s}x${s}.png"
done
# @2x variants reuse the next size up where one exists.
cp assets/icons/turtle64_32.png   "$ICONSET/icon_16x16@2x.png"
cp assets/icons/turtle64_64.png   "$ICONSET/icon_32x32@2x.png"
cp assets/icons/turtle64_256.png  "$ICONSET/icon_128x128@2x.png"
cp assets/icons/turtle64_512.png  "$ICONSET/icon_256x256@2x.png"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/turtle64.icns"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Turtle64</string>
  <key>CFBundleDisplayName</key><string>Turtle64</string>
  <key>CFBundleIdentifier</key><string>io.github.derekturtleroe.Turtle64</string>
  <key>CFBundleExecutable</key><string>turtle64</string>
  <key>CFBundleIconFile</key><string>turtle64</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${SHORT_VERSION}</string>
  <key>CFBundleVersion</key><string>${SHORT_VERSION}</string>
  <key>Turtle64ReleaseVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF

# Ad-hoc signature so Apple Silicon will run the unsigned bundle.
codesign --force --deep --sign - "$APP"

STAGE="dist/dmg"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "Turtle64" -srcfolder "$STAGE" -ov -format UDZO "$OUT"
