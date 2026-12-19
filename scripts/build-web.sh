#!/bin/sh
# Builds the web viewer into web/pkg.
#
# Requires the wasm32-unknown-unknown target and a wasm-bindgen CLI whose
# version matches the wasm-bindgen crate in crates/viewwire-web/Cargo.toml.
set -eu

cd "$(dirname "$0")/.."

cargo build -p viewwire-web --target wasm32-unknown-unknown --release
wasm-bindgen \
    --target web \
    --no-typescript \
    --out-dir web/pkg \
    target/wasm32-unknown-unknown/release/viewwire_web.wasm

echo "Built web/pkg ($(du -h web/pkg/viewwire_web_bg.wasm | cut -f1) of WebAssembly)"
