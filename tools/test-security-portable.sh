#!/usr/bin/env sh
# Isolated harness: the exact product modules are compiled independently of macOS GUI crates.
set -eu
cd "$(dirname "$0")/.."
repo=$(pwd)
box=$(mktemp -d)
trap 'rm -rf "$box"' EXIT
mkdir "$box/tests" "$box/src"
ln -s "$repo/src/tauri_commands" "$box/src/tauri_commands"
ln -s "$repo/src/scanner" "$box/src/scanner"
cp Cargo.lock "$box/Cargo.lock"
cp tests/security_audit.rs "$box/tests/"
printf '#![forbid(unsafe_code)]\n' > "$box/src/lib.rs"
cat > "$box/Cargo.toml" <<'TOML'
[package]
name="maccare-audit-portable"
version="0.0.0"
edition="2024"
[dependencies]
libc="=0.2.190"
serde={version="=1.0.229",features=["derive"]}
serde_json="1"
cap-std="=4.0.3"
plist="=1.10.1"
tempfile="=3.27.0"
TOML
cargo test --offline --manifest-path "$box/Cargo.toml" --test security_audit
