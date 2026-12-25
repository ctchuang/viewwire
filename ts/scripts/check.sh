#!/bin/sh
# Runs every check of the TypeScript library. ../scripts/check.sh calls
# it. Needs Bun, at the version WireOS's tools.lock names.
set -eu
cd "$(dirname "$0")/.."

echo "==> packages"
# Exactly what bun.lock names, verified by its hashes, and without
# running any package's install script.
bun install --frozen-lockfile --ignore-scripts --silent
echo "==> protocol"
./scripts/generate.sh
if [ -n "$(git status --porcelain gen)" ]; then
    echo "gen/ is not what the .proto files generate; commit it" >&2
    exit 1
fi
echo "==> the display's scene, for the tests"
../scripts/build-test-scene.sh
echo "==> format"
bun fmt --check src test
echo "==> lint"
bun lint src test
echo "==> types"
bun run tsc
echo "==> tests"
bun test
echo "==> audit"
bun audit
