#!/bin/sh
# Sets the version of everything in this repository to $1, such as 0.3.0,
# without committing. WireOS's scripts/release-world.sh calls it in every
# repository, so that all of them carry the version of the system.
set -eu

cd "$(dirname "$0")/.."

if [ $# -ne 1 ]; then
    echo "usage: scripts/set-version.sh VERSION" >&2
    exit 2
fi

# The only line of the workspace's Cargo.toml that starts with `version`
# is the one every crate inherits.
sed "s/^version = \".*\"\$/version = \"$1\"/" Cargo.toml > Cargo.toml.new
mv Cargo.toml.new Cargo.toml
# Brings the crates' entries in Cargo.lock up to date, and nothing else.
cargo update --workspace --offline --quiet
