#!/bin/sh
# Rebuilds assets/icons/png/*.png from assets/icons/svg/*.svg.
#
# The icons are generated once at development time and committed; the app only
# embeds the PNGs. Run this after editing an SVG, then run `cargo test`.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
size=${1:-96}

for svg in "$root"/assets/icons/svg/*.svg; do
    name=$(basename "$svg" .svg)
    swift "$root/tools/svgtopng.swift" "$svg" "$root/assets/icons/png/$name.png" "$size"
done
