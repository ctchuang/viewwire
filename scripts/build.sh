#!/bin/sh
# Builds what this repository gives a system that uses it, the web
# display, and puts it in DIR/web: the files a server has to serve.
#
#   scripts/build.sh DIR
#
# The other repositories of the wireos-dev organization have a script of
# this name and form too, which is how the wireos repository builds all of
# them. To build the web display in place, for work on it, run
# scripts/build-web.sh.
set -eu

if [ $# != 1 ]; then
    echo "usage: $0 DIR" >&2
    exit 2
fi
mkdir -p "$1"
dir=$(cd "$1" && pwd)

cd "$(dirname "$0")/.."
./scripts/build-web.sh
rm -rf "$dir/web"
cp -R web "$dir/web"
echo "Built the web display into $dir/web"
