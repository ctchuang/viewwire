#!/bin/sh
# Runs every check that CI runs: formatting, lints for the native and
# WebAssembly targets with warnings treated as errors, and all tests.
set -eu

cd "$(dirname "$0")/.."

echo "==> rustfmt"
cargo fmt --all --check
echo "==> clippy (native)"
cargo clippy --workspace --all-targets -- -D warnings
echo "==> clippy (wasm32)"
cargo clippy -p viewwire-web --target wasm32-unknown-unknown -- -D warnings
echo "==> tests"
cargo test --workspace
echo "All checks passed."
