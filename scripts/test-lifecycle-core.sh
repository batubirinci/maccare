#!/bin/sh
# Compile the exact production scanner and fixture acceptance tests without a desktop SDK.
set -eu
repo=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/src/scanner" "$tmp/tests"
cp "$repo/src/scanner/orphans.rs" "$tmp/src/scanner/"
cp "$repo/tests/orphans_and_reset.rs" "$tmp/tests/"
cp "$repo/Cargo.lock" "$tmp/"
cat > "$tmp/Cargo.toml" <<'TOML'
[package]
name="maccare-lifecycle-eval"
version="0.1.0"
edition="2024"
[dependencies]
cap-std="=4.0.3"
plist="=1.10.1"
libc="=0.2.190"
sysinfo="=0.39.6"
[dev-dependencies]
tempfile="=3.27.0"
TOML
if [ "${CHECK_LIFECYCLE_LINT:-0}" = 1 ]; then
    cargo clippy --manifest-path "$tmp/Cargo.toml" --test orphans_and_reset "$@" -- -D warnings
    exit
fi
cargo test --manifest-path "$tmp/Cargo.toml" --test orphans_and_reset "$@"
