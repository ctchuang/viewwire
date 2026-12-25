#!/bin/sh
# Makes the library ready for an app in another repository to use from
# this directory: installs the one package it depends on, and, with
# --testing, builds the display's scene that "viewwire/testing" needs.
#
#   ts/scripts/prepare.sh [--testing]
#
# An app reaches the library through a link named node_modules/viewwire
# to this directory.
set -eu
cd "$(dirname "$0")/.."

# Exactly what bun.lock names, verified by its hashes, and without
# running any package's install script.
bun install --frozen-lockfile --ignore-scripts --silent
if [ "${1:-}" = --testing ]; then
    ../scripts/build-test-scene.sh
fi
