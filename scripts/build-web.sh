#!/bin/sh
# Builds the web display into web/pkg.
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
# The ID names the release and the commits since it, such as v0.2.0 or
# v0.2.0-3-g1a2b3c4. A build of uncommitted changes is marked dirty, with
# the time in UTC, such as v0.2.0-3-g1a2b3c4-dirty.175533Z, so that two of
# them differ; two builds of one commit are the same display.
#
# A system that this display is built into names its own version instead,
# in VIEWWIRE_BUILD_ID: the display shows the ID, and to the user it is
# the system's version, not this library's.
build_id="${VIEWWIRE_BUILD_ID:-}"
if [ -z "$build_id" ]; then
    build_id="$(git describe --tags --always --dirty 2>/dev/null || echo unknown)"
    case "$build_id" in
    *-dirty) build_id="$build_id.$(date -u +%H%M%SZ)" ;;
    esac
fi
VIEWWIRE_BUILD_ID="$build_id" \
    cargo build -p viewwire-web --target wasm32-unknown-unknown --release
# Cargo's output is not always in ./target: a configuration file above
# this repository, or CARGO_TARGET_DIR, can put it elsewhere.
target=$(cargo metadata --format-version 1 --no-deps |
    sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
test -n "$target"
wasm-bindgen \
    --target web \
    --no-typescript \
    --out-dir web/pkg \
    "$target/wasm32-unknown-unknown/release/viewwire_web.wasm"
printf '%s\n' "$build_id" > web/pkg/build-id

echo "Built web/pkg ($(du -h web/pkg/viewwire_web_bg.wasm | cut -f1) of WebAssembly)"
