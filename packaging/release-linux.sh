#!/bin/sh
# Builds the library for Linux as a release has it: in a Debian 13 container,
# so it runs on any distribution with Qt 6.8 or newer (or no Qt, on GTK), and
# not only on ones as new as the machine that built it. The bindings' packages
# take their library from here.
#
#   packaging/release-linux.sh [<out>]
#
# Leaves libmitsuami-<version>-linux-<arch>.tar.xz in <out> (by default
# target/release-linux/out): an install under usr/local, with the headers, the
# registry, extras' plug-in and the licences. It builds what's committed
# (HEAD), and needs podman. The crates are downloaded here, by Cargo with
# this machine's access to their repositories; the build itself has no network.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
work=$root/target/release-linux
mkdir -p "${1:-$work/out}"
out=$(cd "${1:-$work/out}" && pwd)
cd "$root"

if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "warning: changes that aren't committed aren't in the release" >&2
fi

# A new export and an empty target folder each time: Cargo takes vendored
# sources as never changing, so one kept from before a lock move gives a
# library with some crates old and some new, and no error.
rm -rf "$work/src" "$work/build"
mkdir -p "$work/src" "$work/build"
git archive HEAD | tar -x -C "$work/src"
mkdir "$work/src/.cargo"
# (Not --quiet, which leaves out the config it prints.)
(cd "$work/src" && cargo vendor --locked vendor >.cargo/config.toml)

rust=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
podman build --tag libmitsuami-release-linux --build-arg "RUST=$rust" packaging/release-linux
# (label=disable: SELinux would keep the container from the folders.)
podman run --rm --network=none --security-opt label=disable \
    --env CARGO_BUILD_JOBS --env "SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)" \
    --volume "$work/src:/src" --volume "$work/build:/build" --volume "$out:/out" \
    libmitsuami-release-linux sh /src/packaging/release-linux/build.sh
rm -rf "$work/src" "$work/build"
echo "in $out"
