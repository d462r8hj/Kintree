#!/usr/bin/env bash
# Builds the SwiftUI app: dist-mac/swiftui/Kintree.app (Apple Silicon + Intel).
#   macos/build.sh            release build
#   macos/build.sh --debug    quicker, Apple Silicon only
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
[ "$(uname)" = "Darwin" ] || { echo "macOS only – skipped."; exit 0; }
export MACOSX_DEPLOYMENT_TARGET=15.0
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
mkdir -p target/core-mac
if [ "${1:-}" = "--debug" ]; then
  cargo build -p kintree-core --release --target aarch64-apple-darwin
  cp target/aarch64-apple-darwin/release/libkintree_core.a target/core-mac/
  (cd macos && swift build)
  BIN=macos/.build/debug/Kintree
else
  rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null 2>&1 || true
  cargo build -p kintree-core --release --target aarch64-apple-darwin
  cargo build -p kintree-core --release --target x86_64-apple-darwin
  lipo -create target/aarch64-apple-darwin/release/libkintree_core.a target/x86_64-apple-darwin/release/libkintree_core.a -output target/core-mac/libkintree_core.a
  (cd macos && swift build -c release --arch arm64 --arch x86_64)
  BIN="$(cd macos && swift build -c release --arch arm64 --arch x86_64 --show-bin-path)/Kintree"
fi
APP=dist-mac/swiftui/Kintree.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/strings"
cp "$BIN" "$APP/Contents/MacOS/Kintree"
cp assets/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cp windows/Kintree/Strings/windows.json linux/strings/linux.json macos/strings/mac.json "$APP/Contents/Resources/strings/"
# document types: the same as the egui app's Info.plist (build-mac.sh)
DOCS=$(sed -n '/<key>CFBundleDocumentTypes<\/key>/,/<key>NSHumanReadableCopyright<\/key>/p' build-mac.sh | sed '$d')
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Kintree</string>
  <key>CFBundleDisplayName</key><string>Kintree</string>
  <key>CFBundleIdentifier</key><string>org.kintree.app</string>
  <key>CFBundleExecutable</key><string>Kintree</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleDevelopmentRegion</key><string>de</string>
  <key>CFBundleLocalizations</key><array><string>de</string><string>en</string></array>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>LSMinimumSystemVersion</key><string>15.0</string>
  <key>NSHighResolutionCapable</key><true/>
${DOCS}
  <key>NSHumanReadableCopyright</key><string>Kintree · MIT</string>
</dict>
</plist>
PLIST
plutil -lint "$APP/Contents/Info.plist" >/dev/null
xattr -cr "$APP" 2>/dev/null || true
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || echo "note: ad-hoc signing failed"
echo "SwiftUI app ready: $APP ($(lipo -archs "$APP/Contents/MacOS/Kintree"))"
