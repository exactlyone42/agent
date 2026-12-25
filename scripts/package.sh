#!/bin/sh
set -eu

if [ $# -ne 2 ] || [ "${1%.pub}" = "$1" ]; then
    echo "usage: sh scripts/package.sh <release key ending in .pub> <new folder>" >&2
    exit 2
fi
key=$1
release=$2
repo=$(cd "$(dirname "$0")/.." && pwd)
platform=x86_64-unknown-linux-gnu
program=agent-platform

mkdir "$release"
mkdir -p "$repo/target"
build=$(mktemp -d "$repo/target/package.XXXXXX")
trap 'rm -rf "$build"' EXIT
trap 'exit 1' HUP INT TERM
(
    cd "$repo"
    CARGO_TARGET_DIR=$build CARGO_ENCODED_RUSTFLAGS=--remap-path-prefix=$HOME=/build \
        cargo build --release --locked -p $program --target $platform
)
cp "$build/$platform/release/$program" "$release"
(cd "$release" && sha256sum $program > SHA256SUMS)
ssh-keygen -Y sign -f "$key" -n agent-platform-release "$release/SHA256SUMS"
sed "s|@RELEASE_KEY@|$(cut -d ' ' -f 1,2 "$key")|" "$repo/scripts/install.sh" > "$release/install.sh"
