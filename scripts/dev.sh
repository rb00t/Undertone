#!/bin/bash
# Quick build, installed to ~/Applications.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/package.sh debug
pkill -f "$HOME/Applications/Undertone.app/Contents/MacOS/undertone" || true
sleep 0.5
rm -rf ~/Applications/Undertone.app
cp -R dist/Undertone.app ~/Applications/
