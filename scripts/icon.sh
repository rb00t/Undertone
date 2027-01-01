#!/bin/bash
# Draws the icon again. Only needed after changing crates/app/examples/icon.rs.
set -euo pipefail
cd "$(dirname "$0")/.."
work="$(mktemp -d)/Undertone.iconset"
mkdir -p "$work"
cargo run -q -p undertone --example icon -- "$work/icon_512x512@2x.png"
for size in 16 32 128 256 512; do
  sips -z $size $size "$work/icon_512x512@2x.png" --out "$work/icon_${size}x${size}.png" >/dev/null
  if [[ $size != 512 ]]; then
    sips -z $((size * 2)) $((size * 2)) "$work/icon_512x512@2x.png" --out "$work/icon_${size}x${size}@2x.png" >/dev/null
  fi
done
iconutil -c icns "$work" -o scripts/Undertone.icns
echo "$work"
