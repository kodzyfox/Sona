#!/bin/sh
# Native routing uses synthetic controls. Clipboard tests use a private board.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -f "$tmp/run"; rmdir "$tmp"' EXIT
for name in fn insertion access pasteboard; do
  clang -fobjc-arc -framework AppKit -framework AVFoundation \
    -framework ApplicationServices -framework Carbon "scripts/test-$name.m" -o "$tmp/run"
  "$tmp/run"
done
