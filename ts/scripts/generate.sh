#!/bin/sh
# Writes gen, the protocol's types, from the .proto files in ../proto.
# The result is committed; scripts/check.sh fails if it is out of date.
set -eu
cd "$(dirname "$0")/.."
rm -rf gen
# The generators are written for Node; --bun runs them with Bun.
bun run --bun buf generate ../proto --template buf.gen.yaml
