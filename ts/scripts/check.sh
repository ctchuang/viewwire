#!/bin/sh
# Runs every check of the TypeScript library. ../scripts/check.sh calls
# it. Needs Bun, at the version WireOS's tools.lock names.
set -eu
cd "$(dirname "$0")/.."

echo "==> packages, and the display's scene for the tests"
./scripts/prepare.sh --testing
echo "==> protocol"
./scripts/generate.sh
if [ -n "$(git status --porcelain gen)" ]; then
    echo "gen/ is not what the .proto files generate; commit it" >&2
    exit 1
fi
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
