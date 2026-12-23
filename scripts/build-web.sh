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
# The ID names the release and the commits since it, such as
# v0.2.0-3-g1a2b3c4, marked dirty if built from uncommitted changes, and
# ends with the time, so that two builds of the same changes differ.
version="$(git describe --tags --always --dirty 2>/dev/null || echo unknown)"
build_id="$version+$(date -u +%Y%m%dT%H%M%SZ)"
VIEWWIRE_BUILD_ID="$build_id" \
    cargo build -p viewwire-web --target wasm32-unknown-unknown --release
wasm-bindgen \
    --target web \
    --no-typescript \
    --out-dir web/pkg \
    target/wasm32-unknown-unknown/release/viewwire_web.wasm
printf '%s\n' "$build_id" > web/pkg/build-id

echo "Built web/pkg ($(du -h web/pkg/viewwire_web_bg.wasm | cut -f1) of WebAssembly)"
