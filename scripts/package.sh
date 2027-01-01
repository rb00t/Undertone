#!/bin/bash
# Builds dist/Undertone.app and dist/Undertone.dmg for Apple silicon.
# Pass "debug" for a quick build without the disk image.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0
kind="${1:-release}"
# Keeps the builder's folder names out of the app.
if [[ "$kind" == release ]]; then
  RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$PWD=/undertone" cargo build --release
else
  cargo build
fi
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
# Cargo wants three numbers. People see 1.0 rather than 1.0.0.
version="${version%.0}"
app="dist/Undertone.app"
rm -rf "$app" dist/Undertone.zip dist/Undertone.dmg
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
sed "s/VERSION/$version/" scripts/Info.plist > "$app/Contents/Info.plist"
cp "target/$kind/undertone" "target/$kind/undertone-colors" "$app/Contents/MacOS/"
if [[ -f scripts/Undertone.icns ]]; then cp scripts/Undertone.icns "$app/Contents/Resources/"; fi
# Set SIGN_AS to a Developer ID to sign for other people's Macs. "-" signs for this Mac only.
codesign --force --options runtime --sign "${SIGN_AS:--}" "$app/Contents/MacOS/undertone-colors"
codesign --force --options runtime --sign "${SIGN_AS:--}" "$app"
codesign --verify --deep --strict "$app"
if [[ "$kind" == release ]]; then
  disk="$(mktemp -d)"
  trap 'rm -rf "$disk"' EXIT
  cp -R "$app" "$disk/"
  ln -s /Applications "$disk/Applications"
  # Only an app signed with a Developer ID opens without macOS asking first.
  if [[ "${SIGN_AS:--}" == "-" ]]; then cp "scripts/How to install.txt" "$disk/"; fi
  hdiutil create -quiet -volname Undertone -srcfolder "$disk" -format UDZO dist/Undertone.dmg
  if [[ "${SIGN_AS:--}" != "-" ]]; then codesign --sign "$SIGN_AS" dist/Undertone.dmg; fi
fi
echo "Built $app $version"
