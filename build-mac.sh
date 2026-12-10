#!/usr/bin/env bash
# Builds the native macOS app: dist-mac/Kintree.app (Apple Silicon + Intel) and dist-mac/Kintree.dmg
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
[ "$(uname)" = "Darwin" ] || { echo "macOS-Build nur auf einem Mac möglich – übersprungen."; exit 0; }
export MACOSX_DEPLOYMENT_TARGET=11.0
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null 2>&1 || true
cargo build --release --bin kintree --target aarch64-apple-darwin
BINS=(target/aarch64-apple-darwin/release/kintree)
if cargo build --release --bin kintree --target x86_64-apple-darwin; then
  BINS+=(target/x86_64-apple-darwin/release/kintree)
fi
APP=dist-mac/Kintree.app
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create "${BINS[@]}" -output "$APP/Contents/MacOS/kintree"
cp assets/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Kintree</string>
  <key>CFBundleDisplayName</key><string>Kintree</string>
  <key>CFBundleIdentifier</key><string>org.kintree.app</string>
  <key>CFBundleExecutable</key><string>kintree</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleDevelopmentRegion</key><string>de</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>Gramps XML</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSHandlerRank</key><string>Default</string>
      <key>LSItemContentTypes</key><array><string>org.gramps-project.gramps-xml</string></array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>Gramps Package</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key><array><string>org.gramps-project.gramps-package</string></array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>GEDCOM</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key><array><string>org.gedcom.gedcom</string></array>
    </dict>
  </array>
  <key>UTImportedTypeDeclarations</key>
  <array>
    <dict>
      <key>UTTypeIdentifier</key><string>org.gramps-project.gramps-xml</string>
      <key>UTTypeDescription</key><string>Gramps XML</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>gramps</string></array></dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>org.gramps-project.gramps-package</string>
      <key>UTTypeDescription</key><string>Gramps Package</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>gpkg</string></array></dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>org.gedcom.gedcom</string>
      <key>UTTypeDescription</key><string>GEDCOM</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>ged</string><string>gedcom</string></array></dict>
    </dict>
  </array>
  <key>NSHumanReadableCopyright</key><string>Kintree</string>
</dict>
</plist>
PLIST
xattr -cr "$APP" 2>/dev/null || true
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || echo "Hinweis: ad-hoc-Signatur fehlgeschlagen"
hdiutil create -volname Kintree -srcfolder "$APP" -ov -format UDZO dist-mac/Kintree.dmg >/dev/null 2>&1
echo "macOS app ready: $APP ($(lipo -archs "$APP/Contents/MacOS/kintree"))"
