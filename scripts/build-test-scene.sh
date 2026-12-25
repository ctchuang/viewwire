#!/bin/sh
# Compiles the display's scene to WebAssembly for the tests of the
# TypeScript library, into ts/test/scene, which is not committed. Needs
# the wasm32-unknown-unknown target and the wasm-bindgen CLI, as
# scripts/build-web.sh does.
set -eu
cd "$(dirname "$0")/.."

cargo build -p viewwire-test-scene --target wasm32-unknown-unknown --release
# Cargo's output is not always in ./target.
target=$(cargo metadata --format-version 1 --no-deps |
    sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
test -n "$target"
rm -rf ts/test/scene
wasm-bindgen \
    --target experimental-nodejs-module \
    --out-dir ts/test/scene \
    "$target/wasm32-unknown-unknown/release/viewwire_test_scene.wasm"
