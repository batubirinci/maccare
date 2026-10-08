#!/bin/sh
# Builds target/MacCare.app: a double-clickable macOS application bundle.
#
# Usage: tools/build-app.sh [--release]
#
# The binary is copied into the bundle, so the .app keeps working after it is
# dragged to another folder (the app embeds its icons and reads no files from
# the checkout at runtime). Re-run this script after changing the code.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
profile=debug
output="$root/target/debug"
build_flag=
if [ "${1:-}" = "--release" ]; then
    profile=release
    output="$root/target/release"
    build_flag=--release
fi

cd "$root"
# shellcheck disable=SC2086 # $build_flag is intentionally either empty or one flag.
cargo build $build_flag

version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
[ -n "$version" ] || version=0.0.0

app="$root/target/MacCare.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$output/maccare" "$app/Contents/MacOS/maccare"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleExecutable</key>
	<string>maccare</string>
	<key>CFBundleIdentifier</key>
	<string>org.maccare.OpenSource</string>
	<key>CFBundleName</key>
	<string>MacCare</string>
	<key>CFBundleDisplayName</key>
	<string>MacCare</string>
	<key>CFBundleIconFile</key>
	<string>MacCare</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleVersion</key>
	<string>$version</string>
	<key>CFBundleShortVersionString</key>
	<string>$version</string>
	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
PLIST

# Dock icon, drawn from the same SVG the UI embeds.
iconset="$root/target/MacCare.iconset"
brand="$root/assets/icons/svg/brand_maccare.svg"
if command -v swift >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1 && [ -f "$brand" ]; then
    rm -rf "$iconset"
    mkdir -p "$iconset"
    swift "$root/tools/appicon.swift" "$brand" "$iconset"
    iconutil -c icns "$iconset" -o "$app/Contents/Resources/MacCare.icns"
    rm -rf "$iconset"
else
    echo "warning: no app icon (needs swift, iconutil and $brand)" >&2
fi

plutil -lint "$app/Contents/Info.plist"
# Ad-hoc signing keeps macOS from refusing the bundle on Apple silicon.
if command -v codesign >/dev/null 2>&1; then
    codesign --force --sign - "$app" >/dev/null 2>&1 || true
fi

echo "built $app ($profile, version $version)"
echo "open it with: open $app"
