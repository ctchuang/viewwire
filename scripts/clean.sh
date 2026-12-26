#!/bin/sh
# Removes what building and checking generated in this repository.
set -eu

cd "$(dirname "$0")/.."
rm -rf target fuzz/target web/pkg ts/node_modules ts/test/scene
