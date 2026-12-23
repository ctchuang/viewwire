#!/bin/sh
# Builds the web viewer into web/pkg.
#
# Requires the wasm32-unknown-unknown target and a wasm-bindgen CLI whose
# version matches the wasm-bindgen crate in crates/viewwire-web/Cargo.toml.
set -eu

cd "$(dirname "$0")/.."

# A mismatched CLI fails only after the build, with an unclear schema error.
wanted=$(sed -n 's/^wasm-bindgen = "=\(.*\)"$/\1/p' crates/viewwire-web/Cargo.toml)
if ! command -v wasm-bindgen > /dev/null; then
    echo "wasm-bindgen is not installed. Install it with:" >&2
    echo "  cargo install --locked wasm-bindgen-cli --version $wanted" >&2
    exit 1
fi
found=$(wasm-bindgen --version | cut -d' ' -f2)
if [ "$found" != "$wanted" ]; then
    echo "wasm-bindgen $found is installed, but the crate needs $wanted. Install it with:" >&2
    echo "  cargo install --locked wasm-bindgen-cli --version $wanted" >&2
    exit 1
fi

# A page that runs another build reloads when it connects again.
# Built from uncommitted changes, it is marked dirty, since the commit
# alone does not say what it contains.
commit="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
if [ -n "$(git status --porcelain 2>/dev/null)" ]; then
    commit="$commit-dirty"
fi
build_id="$(date -u +%Y%m%dT%H%M%SZ)-$commit"
VIEWWIRE_BUILD_ID="$build_id" \
    cargo build -p viewwire-web --target wasm32-unknown-unknown --release
wasm-bindgen \
    --target web \
    --no-typescript \
    --out-dir web/pkg \
    target/wasm32-unknown-unknown/release/viewwire_web.wasm
printf '%s\n' "$build_id" > web/pkg/build-id

echo "Built web/pkg ($(du -h web/pkg/viewwire_web_bg.wasm | cut -f1) of WebAssembly)"
