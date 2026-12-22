#!/bin/bash
set -euo pipefail          # stop at the first error
cd "$(dirname "$0")/.."    # run from the project root

VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
APP=target/rstats.app

cargo build --release
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp target/release/rstats "$APP/Contents/MacOS/"
mkdir -p "$APP/Contents/Resources"
cp assets/rstats.icns "$APP/Contents/Resources/"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>rstats</string>
  <key>CFBundleIdentifier</key><string>io.github.hkp4064.rstats</string>
  <key>CFBundleExecutable</key><string>rstats</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleIconFile</key><string>rstats</string>
  <key>LSUIElement</key><true/>
</dict></plist>
EOF

codesign --force --sign - "$APP"    # free local ("ad-hoc") signature
ditto -c -k --keepParent "$APP" "target/rstats-v$VERSION-macos-$(uname -m).zip"
