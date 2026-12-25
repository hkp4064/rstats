#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
ARCH=$(uname -m)

cargo build --release

case "$(uname -s)" in
  Darwin)
    APP=target/rstats.app
    rm -rf "$APP"
    mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
    cp target/release/rstats "$APP/Contents/MacOS/"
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
    codesign --force --sign - "$APP"
    ditto -c -k --keepParent "$APP" "target/rstats-v$VERSION-macos-$ARCH.zip"
    ;;
  Linux)
    STAGE=target/rstats-linux
    rm -rf "$STAGE"
    mkdir -p "$STAGE"
    cp target/release/rstats "$STAGE/"
    tar -czf "target/rstats-v$VERSION-linux-$ARCH.tar.gz" -C target "rstats-linux"
    ;;
esac
