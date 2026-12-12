#!/bin/sh
# Builds libmitsuami with each build system, installs it into a scratch
# prefix, and builds and runs examples/hello against it every way an app
# can use it: CMake (find_package, add_subdirectory, FetchContent), Meson
# (pkg-config, subproject) and make (pkg-config). Builds the counter in
# examples/counter each way it's written too.
#
#   tests/build-systems.sh [--extras] [scratch folder]
#
# Linux and macOS. The scratch folder defaults to a new temporary one.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
extras=0
if [ "${1:-}" = --extras ]; then
    extras=1
    shift
fi
work=${1:-$(mktemp -d)}
mkdir -p "$work"
echo "scratch: $work"
# Installs start empty, so they show what this run installed.
rm -rf "$work/make/prefix" "$work/cmake/prefix" "$work/meson/prefix"

cmake_extras=-DMITSUAMI_EXTRAS=$( [ $extras = 1 ] && echo ON || echo OFF )
meson_extras=-Dextras=$( [ $extras = 1 ] && echo true || echo false )
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
# The soname's version is the major: the C API's.
major=${version%%.*}
minor=${version#*.}
minor=${minor%%.*}

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

# Runs a built hello with its prefix's lib folder on the loader's path, if
# it has one (the CMake builds carry an rpath and don't need it). It prints
# the library's API version, whose major and minor are libmitsuami's, and
# its extensions.
run() {
    out=$(LD_LIBRARY_PATH="${2:-}" DYLD_LIBRARY_PATH="${2:-}" "$1") || fail "$1 didn't run"
    case $(echo "$out" | head -n 1) in
        "mitsuami $major.$minor."*) ;;
        *) fail "$1 printed: $out" ;;
    esac
    if [ $extras = 1 ]; then
        echo "$out" | grep -qx 'MIMI_ROP_extras [0-9]*' || fail "$1: no MIMI_ROP_extras in: $out"
    else
        ! echo "$out" | grep -q '^MIMI_ROP_extras' || fail "$1: MIMI_ROP_extras without extras"
    fi
    echo "ok: $1: $(echo "$out" | tr '\n' ' ')"
}

# What an install holds, whichever build system made it.
check_install() {
    prefix=$1
    lib=$prefix/lib
    [ -d "$lib" ] || lib=$prefix/lib64
    if [ "$(uname -s)" = Darwin ]; then
        dylib=libmitsuami.$major.dylib
        [ -f "$lib/$dylib" ] || fail "$prefix: no $dylib"
        [ "$(readlink "$lib/libmitsuami.dylib")" = "$dylib" ] || fail "$prefix: libmitsuami.dylib link"
        [ "$(otool -D "$lib/$dylib" | tail -n 1)" = "@rpath/$dylib" ] || fail "$prefix: install name"
        otool -L "$lib/$dylib" | grep -q "compatibility version $major\.$minor\.0" \
            || fail "$prefix: compatibility version"
    else
        [ -f "$lib/libmitsuami.so.$version" ] || fail "$prefix: no libmitsuami.so.$version"
        [ "$(readlink "$lib/libmitsuami.so.$major")" = "libmitsuami.so.$version" ] || fail "$prefix: libmitsuami.so.$major link"
        [ "$(readlink "$lib/libmitsuami.so")" = "libmitsuami.so.$major" ] || fail "$prefix: libmitsuami.so link"
        soname=$(readelf -d "$lib/libmitsuami.so.$version" | sed -n 's/.*SONAME.*\[\(.*\)\]/\1/p')
        [ "$soname" = "libmitsuami.so.$major" ] || fail "$prefix: soname is $soname"
    fi
    include=$prefix/include/mitsuami
    registry=$prefix/share/mitsuami/registry
    for f in "$include/mitsuami.h" "$include/mitsuami_helpers.h" "$include/mitsuami_rop_wayland_surface.h" "$include/mitsuami_rop_win32_surface.h" \
        "$registry/mimi.xml" "$registry/mimi_rop_wayland_surface.xml"; do
        [ -f "$f" ] || fail "$prefix: no $f"
    done
    if [ $extras = 1 ]; then
        [ -f "$include/mitsuami_rop_extras.h" ] || fail "$prefix: no mitsuami_rop_extras.h"
        [ -f "$registry/mimi_rop_extras.xml" ] || fail "$prefix: no mimi_rop_extras.xml"
    else
        [ ! -e "$include/mitsuami_rop_extras.h" ] || fail "$prefix: mitsuami_rop_extras.h without extras"
        [ ! -e "$registry/mimi_rop_extras.xml" ] || fail "$prefix: mimi_rop_extras.xml without extras"
    fi
    pc=$lib/pkgconfig/mitsuami.pc
    [ "$(PKG_CONFIG_PATH=$lib/pkgconfig pkg-config --modversion mitsuami)" = "$version" ] || fail "$pc: version"
    [ "$(PKG_CONFIG_PATH=$lib/pkgconfig pkg-config --variable=registrydir mitsuami)" -ef "$registry" ] \
        || fail "$pc: registrydir"
    echo "ok: $prefix holds the library, its headers, its registry and mitsuami.pc"
}

meson_version=$(sed -n "s/^  version: '\([^']*\)'.*/\1/p" "$root/meson.build")
[ "$meson_version" = "$version" ] || fail "meson.build says $meson_version, Cargo.toml $version"

echo "== make"
make -C "$root" STAGE="$work/make/stage" CARGO_DIR="$work/make/cargo" EXTRAS=$extras \
    install PREFIX="$work/make/prefix"
check_install "$work/make/prefix"
mkdir -p "$work/make/example"
PKG_CONFIG_PATH="$work/make/prefix/lib/pkgconfig" \
    make -C "$root/examples/make" -B hello
mv "$root/examples/make/hello" "$work/make/example/hello"
run "$work/make/example/hello" "$work/make/prefix/lib"

# The counter on the C API and with the helpers, as strict C99 and C11.
# Built and linked, not run: it opens a window.
for std in c99 c11; do
    for counter in counter counter_helpers; do
        ${CC:-cc} -std=$std -Wall -Wextra -pedantic -Werror -o "$work/make/example/$counter-$std" \
            "$root/examples/counter/$counter.c" \
            $(PKG_CONFIG_PATH="$work/make/prefix/lib/pkgconfig" pkg-config --cflags --libs mitsuami) \
            || fail "$counter.c doesn't build as $std"
    done
done
echo "ok: the counters build"

echo "== cmake"
cmake -S "$root" -B "$work/cmake/build" -DCMAKE_INSTALL_PREFIX="$work/cmake/prefix" \
    -DCMAKE_INSTALL_LIBDIR=lib "$cmake_extras"
cmake --build "$work/cmake/build"
cmake --install "$work/cmake/build"
check_install "$work/cmake/prefix"

cmake -S "$root/examples/cmake-find-package" -B "$work/cmake/find-package" \
    -DCMAKE_PREFIX_PATH="$work/cmake/prefix"
cmake --build "$work/cmake/find-package"
run "$work/cmake/find-package/hello"

cmake -S "$root/examples/cmake-subdirectory" -B "$work/cmake/subdirectory" "$cmake_extras"
cmake --build "$work/cmake/subdirectory"
run "$work/cmake/subdirectory/hello"

cmake -S "$root/examples/cmake-fetchcontent" -B "$work/cmake/fetchcontent" \
    -DFETCHCONTENT_SOURCE_DIR_MITSUAMI="$root" "$cmake_extras"
cmake --build "$work/cmake/fetchcontent"
run "$work/cmake/fetchcontent/hello"

echo "== meson"
meson setup --wipe "$work/meson/build" "$root" --prefix="$work/meson/prefix" --libdir=lib "$meson_extras" \
    || meson setup "$work/meson/build" "$root" --prefix="$work/meson/prefix" --libdir=lib "$meson_extras"
meson install -C "$work/meson/build"
check_install "$work/meson/prefix"

PKG_CONFIG_PATH="$work/meson/prefix/lib/pkgconfig" \
    meson setup --reconfigure "$work/meson/pkg-config" "$root/examples/meson" \
    || PKG_CONFIG_PATH="$work/meson/prefix/lib/pkgconfig" meson setup "$work/meson/pkg-config" "$root/examples/meson"
meson compile -C "$work/meson/pkg-config"
run "$work/meson/pkg-config/hello" "$work/meson/prefix/lib"

# A copy of the example with this checkout as its subproject, and no
# pkg-config file to find, so the fallback is what's tested.
rm -rf "$work/meson/subproject-src"
mkdir -p "$work/meson/subproject-src/example/subprojects" "$work/meson/subproject-src/hello"
cp "$root/examples/meson/meson.build" "$work/meson/subproject-src/example/"
cp "$root/examples/hello/hello.c" "$work/meson/subproject-src/hello/"
ln -s "$root" "$work/meson/subproject-src/example/subprojects/mitsuami"
rm -rf "$work/meson/subproject"
PKG_CONFIG_PATH= meson setup "$work/meson/subproject" "$work/meson/subproject-src/example" \
    --force-fallback-for=mitsuami "-Dmitsuami:${meson_extras#-D}"
meson compile -C "$work/meson/subproject"
run "$work/meson/subproject/hello"

echo "all build systems ok"
