#!/bin/sh
# Runs every check that CI runs: formatting, lints for the native and
# WebAssembly targets with warnings treated as errors, all tests, and
# known vulnerabilities in the dependencies.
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
echo "==> cargo-deny"
if command -v cargo-deny >/dev/null; then
    cargo deny check advisories sources
elif [ -n "${CI:-}" ]; then
    echo "cargo-deny is not installed" >&2
    exit 1
else
    echo "skipped: install it with cargo install --locked cargo-deny"
fi
echo "==> TypeScript"
if command -v bun >/dev/null; then
    ts/scripts/check.sh
elif [ -n "${CI:-}" ]; then
    echo "bun is not installed" >&2
    exit 1
else
    echo "skipped: install Bun, or run WireOS's scripts/check-world.sh, which brings it"
fi
echo "All checks passed."
