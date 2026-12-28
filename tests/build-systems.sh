#!/bin/sh
# Builds libmitsuami with each build system, installs it into a scratch
# prefix, and builds and runs examples/hello against it every way an app
# can use it: CMake (find_package, add_subdirectory, FetchContent), Meson
# (pkg-config, subproject) and make (pkg-config). Builds the counter in
# examples/counter each way it's written too, and runs the wrappers' tests.
#
#   tests/build-systems.sh [--no-extras] [--toolkit <toolkits>] [scratch folder]
#
# Extras' plug-in is built and installed beside the library unless
# --no-extras, as by default: the library loads it as a program runs.
# --toolkit builds one of the library's variants with each build system:
# gtk (GTK 4 alone), kde, gtk-kde (both, chosen as the app starts: Linux's
# default), win32 or win32-fallback. Without it, each builds its default.
#
# Linux, macOS and Windows. On Windows, run it in Git Bash with Visual
# Studio's environment (a developer prompt's, or vcvars64.bat's), and
# Meson and pkgconf on PATH (pip install meson pkgconf). It builds with
# MSVC there, and with CMake and Meson only: the Makefile is for Unix.
# The scratch folder defaults to a new temporary one.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
extras=1
# Not "toolkit": run() sets that to what hello says it runs on.
variant=
while [ $# -gt 0 ]; do
    case $1 in
        --no-extras) extras=0; shift ;;
        --toolkit) variant=$2; shift 2 ;;
        *) break ;;
    esac
done
work=${1:-$(mktemp -d)}
mkdir -p "$work"
echo "scratch: $work"
# Installs start empty, so they show what this run installed.
rm -rf "$work/make/prefix" "$work/cmake/prefix" "$work/meson/prefix"

case $(uname -s) in
    MINGW* | MSYS* | CYGWIN*) windows=1 ;;
    *) windows=0 ;;
esac

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

# One build folder for every packaging's Cargo build, so the crates are built
# once: each still has its own target folder, staging and install. Not where
# Cargo has one already (build.build-dir in the environment, or in a config it
# reads: the checkout's and each folder above it, then CARGO_HOME's), which
# this would override.
configured() {
    dir=$root
    while :; do
        grep -qsE '^[[:space:]]*build-dir[[:space:]]*=' "$dir/.cargo/config.toml" "$dir/.cargo/config" \
            && return 0
        [ "$dir" = / ] && break
        dir=$(dirname "$dir")
    done
    cargo_home=${CARGO_HOME:-$HOME/.cargo}
    grep -qsE '^[[:space:]]*build-dir[[:space:]]*=' "$cargo_home/config.toml" "$cargo_home/config"
}
if [ -z "${CARGO_BUILD_BUILD_DIR:-}" ] && ! configured; then
    build_dir=$work/cargo-build
    if [ $windows = 1 ]; then
        build_dir=$(cygpath -m "$build_dir")
    fi
    export CARGO_BUILD_BUILD_DIR="$build_dir"
    echo "cargo build folder: $CARGO_BUILD_BUILD_DIR"
fi

# Ninja on Windows, as elsewhere CMake's default makes one build folder per
# build (Visual Studio's generator would make one per configuration), with
# the compiler the environment chose.
generator=
if [ $windows = 1 ]; then
    command -v cl >/dev/null || fail "no cl on PATH: run this in Visual Studio's environment"
    generator=-GNinja
fi

cmake_extras=-DMITSUAMI_EXTRAS=$( [ $extras = 1 ] && echo ON || echo OFF )
meson_extras=-Dextras=$( [ $extras = 1 ] && echo true || echo false )
cmake_toolkit=-DMITSUAMI_TOOLKIT=$variant
meson_toolkit=-Dtoolkit=${variant:-default}
# The variant built: the one asked for, else the platform's default (on
# Linux gtk-kde).
built=$variant
if [ -z "$built" ] && [ "$(uname -s)" = Linux ]; then
    built=gtk-kde
fi
# A library with both Linux toolkits runs GTK's here, for the Broadway
# display, whatever the desktop; the other is run once below.
if [ "$built" = gtk-kde ]; then
    export MITSUAMI_BACKEND=gtk
fi
# A Windows checkout may have CRLF line ends.
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | tr -d '\r' | head -n 1)
# The soname's version is the major: the C API's.
major=${version%%.*}
minor=${version#*.}
minor=${minor%%.*}

# Where a prefix's programs find the library: lib, or on Windows bin, where
# the DLL goes.
runtime_dir() {
    if [ $windows = 1 ]; then echo "$1/bin"; else echo "$1/lib"; fi
}

# Runs a built hello with the library's folder on the loader's path, if it's
# given (the CMake builds carry an rpath, or on Windows a copy of the DLL,
# and don't need it). It prints the library's API version, whose major and
# minor are libmitsuami's, its toolkit, whose *_native extension it must
# list, and its extensions.
run() {
    if [ $windows = 1 ]; then
        out=$(PATH="${2:+$2:}$PATH" "$1") || fail "$1 didn't run"
    else
        out=$(LD_LIBRARY_PATH="${2:-}" DYLD_LIBRARY_PATH="${2:-}" "$1") || fail "$1 didn't run"
    fi
    out=$(printf '%s\n' "$out" | tr -d '\r')
    case $(echo "$out" | head -n 1) in
        "mitsuami $major.$minor."*) ;;
        *) fail "$1 printed: $out" ;;
    esac
    toolkit=$(echo "$out" | sed -n 's/^toolkit //p')
    echo "$out" | grep -qx "MIMI_ROP_${toolkit}_native [0-9]*" \
        || fail "$1: toolkit $toolkit without MIMI_ROP_${toolkit}_native in: $out"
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
    if [ $windows = 1 ]; then
        # The DLL keeps Cargo's name, which its import library records.
        [ -f "$prefix/bin/mitsuami.dll" ] || fail "$prefix: no bin/mitsuami.dll"
        [ -f "$lib/mitsuami.lib" ] || fail "$prefix: no mitsuami.lib"
    elif [ "$(uname -s)" = Darwin ]; then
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
    for f in "$include/mitsuami.h" "$include/mitsuami_helpers.h" "$include/mitsuami.hpp" "$include/mitsuami_rop_wayland_surface.h" "$include/mitsuami_rop_win32_surface.h" \
        "$registry/mimi.xml" "$registry/mimi_rop_wayland_surface.xml"; do
        [ -f "$f" ] || fail "$prefix: no $f"
    done
    for f in LICENSE-MIT LICENSE-APACHE THIRD-PARTY-NOTICES.txt; do
        cmp -s "$root/$f" "$prefix/share/licenses/mitsuami/$f" || fail "$prefix: no $f, or another one"
    done
    # Plug-ins go beside the library, where it looks: with the DLL on Windows.
    if [ $windows = 1 ]; then
        plugin=$prefix/bin/mitsuami/extensions/mitsuami_extras.dll
    elif [ "$(uname -s)" = Darwin ]; then
        plugin=$lib/mitsuami/extensions/libmitsuami_extras.dylib
    else
        plugin=$lib/mitsuami/extensions/libmitsuami_extras.so
    fi
    if [ $extras = 1 ]; then
        [ -f "$plugin" ] || fail "$prefix: no $plugin"
        [ -f "$include/mitsuami_rop_extras.h" ] || fail "$prefix: no mitsuami_rop_extras.h"
        [ -f "$registry/mimi_rop_extras.xml" ] || fail "$prefix: no mimi_rop_extras.xml"
        [ -f "$include/mitsuami_rop_extras_helpers.h" ] || fail "$prefix: no mitsuami_rop_extras_helpers.h"
        [ -f "$include/mitsuami_rop_extras.hpp" ] || fail "$prefix: no mitsuami_rop_extras.hpp"
    else
        [ ! -e "$plugin" ] || fail "$prefix: $plugin without extras"
        [ ! -e "$include/mitsuami_rop_extras.h" ] || fail "$prefix: mitsuami_rop_extras.h without extras"
        [ ! -e "$registry/mimi_rop_extras.xml" ] || fail "$prefix: mimi_rop_extras.xml without extras"
        [ ! -e "$include/mitsuami_rop_extras_helpers.h" ] || fail "$prefix: mitsuami_rop_extras_helpers.h without extras"
        [ ! -e "$include/mitsuami_rop_extras.hpp" ] || fail "$prefix: mitsuami_rop_extras.hpp without extras"
    fi
    pc=$lib/pkgconfig/mitsuami.pc
    [ "$(PKG_CONFIG_PATH=$lib/pkgconfig pkg-config --modversion mitsuami)" = "$version" ] || fail "$pc: version"
    [ "$(PKG_CONFIG_PATH=$lib/pkgconfig pkg-config --modversion mitsuami++)" = "$version" ] || fail "mitsuami++.pc: version"
    [ "$(PKG_CONFIG_PATH=$lib/pkgconfig pkg-config --variable=registrydir mitsuami)" -ef "$registry" ] \
        || fail "$pc: registrydir"
    echo "ok: $prefix holds the library, its headers, its registry and mitsuami.pc"
}

meson_version=$(sed -n "s/^  version: '\([^']*\)'.*/\1/p" "$root/meson.build" | tr -d '\r')
[ "$meson_version" = "$version" ] || fail "meson.build says $meson_version, Cargo.toml $version"

# The third-party notices are what Cargo.lock's crates and the toolchain say.
if cargo about --version >/dev/null 2>&1; then
    python3 "$root/packaging/notices.py" --check || fail "THIRD-PARTY-NOTICES.txt"
    echo "ok: THIRD-PARTY-NOTICES.txt is up to date"
else
    echo "skipped: checking THIRD-PARTY-NOTICES.txt (needs cargo-about)"
fi

strict="-Wall -Wextra -pedantic -Werror"

if [ $windows = 0 ]; then
    echo "== make"
    make -C "$root" STAGE="$work/make/stage" CARGO_DIR="$work/make/cargo" EXTRAS=$extras \
        TOOLKIT="$variant" install PREFIX="$work/make/prefix"
    check_install "$work/make/prefix"
    mkdir -p "$work/make/example"
    # In a copy: it builds in its own folder, which two runs from one checkout would share.
    rm -rf "$work/make/src"
    mkdir -p "$work/make/src"
    cp -R "$root/examples/make" "$root/examples/hello" "$work/make/src/"
    PKG_CONFIG_PATH="$work/make/prefix/lib/pkgconfig" \
        make -C "$work/make/src/make" -B hello
    mv "$work/make/src/make/hello" "$work/make/example/hello"
    run "$work/make/example/hello" "$work/make/prefix/lib"
    # Both toolkits' native extensions, and the other toolkit when it's asked
    # for.
    if [ "$built" = gtk-kde ]; then
        both=$(LD_LIBRARY_PATH="$work/make/prefix/lib" "$work/make/example/hello")
        echo "$both" | grep -qx 'MIMI_ROP_gtk_native [0-9]*' && echo "$both" | grep -qx 'MIMI_ROP_qt_native [0-9]*' \
            || fail "gtk-kde: not both native extensions in: $both"
        MITSUAMI_BACKEND=kirigami run "$work/make/example/hello" "$work/make/prefix/lib"
        echo "$out" | grep -qx 'toolkit qt' || fail "gtk-kde: MITSUAMI_BACKEND=kirigami didn't run Qt: $out"
    fi

    # The counter on the C API and with the helpers, as strict C99 and C11, and
    # on mitsuami.hpp as C++20 (and without exceptions). Built and linked, not
    # run: it opens a window.
    pc() {
        PKG_CONFIG_PATH="$work/make/prefix/lib/pkgconfig" pkg-config "$@"
    }
    for std in c99 c11; do
        for counter in counter counter_helpers; do
            ${CC:-cc} -std=$std $strict -o "$work/make/example/$counter-$std" "$root/examples/counter/$counter.c" \
                $(pc --cflags --libs mitsuami) || fail "$counter.c doesn't build as $std"
        done
    done
    ${CXX:-c++} -std=c++20 $strict -o "$work/make/example/counter-cpp" "$root/examples/counter/counter.cpp" \
        $(pc --cflags --libs mitsuami++) || fail "counter.cpp doesn't build"
    ${CXX:-c++} -std=c++20 $strict -fno-exceptions -DMIMI_HPP_NO_EXCEPTIONS -o "$work/make/example/counter-noexcept" \
        "$root/examples/counter/counter.cpp" $(pc --cflags --libs mitsuami++) \
        || fail "counter.cpp doesn't build without exceptions"
    echo "ok: the counters build"

    # The generated wrappers, laid out by clang-format as libmitsuami-gen leaves them
    # where it's installed: in Google's style, as the hand-written ones are.
    if command -v clang-format >/dev/null; then
        for file in "$work/make/prefix/include/mitsuami/"*_helpers.h "$work/make/prefix/include/mitsuami/"*.hpp; do
            clang-format --dry-run --Werror --style=Google "$file" || fail "$file isn't clang-formatted"
        done
        echo "ok: the wrappers are clang-formatted"
    else
        echo "skipped: the wrappers' layout (clang-format isn't installed)"
    fi

    # The hand-written C and C++ (examples/, tests/), through clang-tidy with the
    # repository's .clang-tidy (the static analyzer, every finding an error), against
    # the installed headers: what they include of the generated wrappers is analyzed
    # too. extras' tests only with extras.
    if command -v clang-tidy >/dev/null; then
        tidy_c="examples/hello/hello.c examples/counter/counter.c examples/counter/counter_helpers.c tests/helpers.c"
        tidy_cpp="examples/counter/counter.cpp tests/cxx17.cpp tests/requests.cpp tests/callbacks.cpp tests/tweaks.cpp tests/embedded.cpp tests/paths.cpp"
        if [ $extras = 1 ]; then
            tidy_c="$tidy_c tests/extras_helpers.c"
            tidy_cpp="$tidy_cpp tests/extras.cpp"
        fi
        for file in $tidy_c; do
            clang-tidy --quiet "$root/$file" -- -std=c11 -I"$work/make/prefix/include" \
                || fail "clang-tidy finds something in $file"
        done
        for file in $tidy_cpp; do
            clang-tidy --quiet "$root/$file" -- -std=c++20 -I"$work/make/prefix/include" \
                || fail "clang-tidy finds something in $file"
        done
        echo "ok: clang-tidy finds nothing"
    else
        echo "skipped: clang-tidy (not installed)"
    fi

    # The wrappers, run: tests/helpers.c, tests/cxx17.cpp, tests/requests.cpp, tests/callbacks.cpp,
    # tests/tweaks.cpp, tests/embedded.cpp and (with extras) tests/extras_helpers.c and tests/extras.cpp make a
    # window and exit on a timer. On Linux nothing opens on the desktop: GTK's are on a Broadway display (its
    # in-memory one), Qt's on its offscreen one, and a library with both toolkits runs them on each. On macOS,
    # AppKit has no such display, so their windows show for a moment.
    ${CC:-cc} -std=c99 $strict -o "$work/make/example/helpers" "$root/tests/helpers.c" $(pc --cflags --libs mitsuami) \
        || fail "tests/helpers.c doesn't build"
    ${CXX:-c++} -std=c++17 $strict -o "$work/make/example/cxx17" "$root/tests/cxx17.cpp" $(pc --cflags --libs mitsuami++) \
        || fail "tests/cxx17.cpp doesn't build as C++17"
    ${CXX:-c++} -std=c++20 $strict -o "$work/make/example/requests" "$root/tests/requests.cpp" \
        $(pc --cflags --libs mitsuami++) || fail "tests/requests.cpp doesn't build"
    ${CXX:-c++} -std=c++17 $strict -o "$work/make/example/callbacks" "$root/tests/callbacks.cpp" \
        $(pc --cflags --libs mitsuami++) || fail "tests/callbacks.cpp doesn't build"
    ${CXX:-c++} -std=c++17 $strict -o "$work/make/example/tweaks" "$root/tests/tweaks.cpp" \
        $(pc --cflags --libs mitsuami++) || fail "tests/tweaks.cpp doesn't build"
    ${CXX:-c++} -std=c++17 $strict -o "$work/make/example/embedded" "$root/tests/embedded.cpp" \
        $(pc --cflags --libs mitsuami++) || fail "tests/embedded.cpp doesn't build"
    ${CXX:-c++} -std=c++17 $strict -o "$work/make/example/paths" "$root/tests/paths.cpp" \
        $(pc --cflags --libs mitsuami++) || fail "tests/paths.cpp doesn't build"
    wrapper_tests="helpers cxx17 requests callbacks tweaks embedded paths"
    if [ $extras = 1 ]; then
        ${CC:-cc} -std=c99 $strict -o "$work/make/example/extras_helpers" "$root/tests/extras_helpers.c" \
            $(pc --cflags --libs mitsuami) || fail "tests/extras_helpers.c doesn't build"
        ${CXX:-c++} -std=c++17 $strict -o "$work/make/example/extras" "$root/tests/extras.cpp" \
            $(pc --cflags --libs mitsuami++) || fail "tests/extras.cpp doesn't build"
        wrapper_tests="$wrapper_tests extras_helpers extras"
    fi
    if [ "$(uname -s)" = Linux ] && command -v gtk4-broadwayd >/dev/null; then
        # A runtime folder of its own, where the display's socket goes: a second gtk4-broadwayd on a
        # taken display replaces the first one's socket, then deletes it, and both runs lose theirs.
        # Its page is on a socket there too, so no port is open.
        runtime=$(mktemp -d)
        display=:5
        XDG_RUNTIME_DIR=$runtime gtk4-broadwayd --unixsocket "$runtime/http" "$display" \
            >"$runtime/log" 2>&1 &
        broadway=$!
        trap 'kill $broadway 2>/dev/null || true; rm -rf "$runtime"' EXIT
        tries=0
        until ls "$runtime"/broadway*.socket >/dev/null 2>&1; do
            tries=$((tries + 1))
            if [ $tries -gt 50 ] || ! kill -0 $broadway 2>/dev/null; then
                cat "$runtime/log" >&2
                fail "gtk4-broadwayd didn't start"
            fi
            sleep 0.1
        done
        # Only the toolkit asked for has a display it can start on, so a test can't pass on the other.
        no_display=:99
        no_platform=none
        if [ "$built" = kde ]; then
            gtk_display=$no_display
            qt_platform=offscreen
        else
            gtk_display=$display
            qt_platform=$no_platform
        fi
        for test in $wrapper_tests; do
            XDG_RUNTIME_DIR=$runtime GDK_BACKEND=broadway BROADWAY_DISPLAY=$gtk_display QT_QPA_PLATFORM=$qt_platform \
                LD_LIBRARY_PATH="$work/make/prefix/lib" \
                timeout 60 "$work/make/example/$test" || fail "tests/$test failed"
        done
        if [ "$built" = gtk-kde ]; then
            for test in $wrapper_tests; do
                XDG_RUNTIME_DIR=$runtime GDK_BACKEND=broadway BROADWAY_DISPLAY=$no_display \
                    MITSUAMI_BACKEND=kirigami QT_QPA_PLATFORM=offscreen \
                    LD_LIBRARY_PATH="$work/make/prefix/lib" \
                    timeout 60 "$work/make/example/$test" || fail "tests/$test failed on Kirigami"
            done
            echo "ok: the wrappers run on Kirigami"
        fi
        echo "ok: the wrappers run"
    elif [ "$(uname -s)" = Darwin ]; then
        for test in $wrapper_tests; do
            # macOS has no timeout(1): perl's alarm ends a test that hangs. The system perl is
            # protected, so SIP drops DYLD_* from its environment: it sets the path itself.
            perl -e '$ENV{DYLD_LIBRARY_PATH} = shift; alarm 60; exec @ARGV or die "$ARGV[0]: $!"' \
                "$work/make/prefix/lib" "$work/make/example/$test" || fail "tests/$test failed"
        done
        echo "ok: the wrappers run"
    else
        echo "skipped: running the wrappers (needs gtk4-broadwayd)"
    fi
fi

echo "== cmake"
cmake $generator -S "$root" -B "$work/cmake/build" -DCMAKE_INSTALL_PREFIX="$work/cmake/prefix" \
    -DCMAKE_INSTALL_LIBDIR=lib "$cmake_extras" "$cmake_toolkit"
cmake --build "$work/cmake/build"
# Again: a build with everything staged already has to work too.
cmake --build "$work/cmake/build"
cmake --install "$work/cmake/build"
check_install "$work/cmake/prefix"

cmake $generator -S "$root/examples/cmake-find-package" -B "$work/cmake/find-package" \
    -DCMAKE_PREFIX_PATH="$work/cmake/prefix"
cmake --build "$work/cmake/find-package"
run "$work/cmake/find-package/hello"
[ -x "$work/cmake/find-package/counter" ] || fail "find_package: no counter"

cmake $generator -S "$root/examples/cmake-subdirectory" -B "$work/cmake/subdirectory" "$cmake_extras" \
    "$cmake_toolkit"
cmake --build "$work/cmake/subdirectory"
run "$work/cmake/subdirectory/hello"

cmake $generator -S "$root/examples/cmake-fetchcontent" -B "$work/cmake/fetchcontent" \
    -DFETCHCONTENT_SOURCE_DIR_MITSUAMI="$root" "$cmake_extras" "$cmake_toolkit"
cmake --build "$work/cmake/fetchcontent"
run "$work/cmake/fetchcontent/hello"

if [ $windows = 1 ]; then
    # What the make section builds with cc elsewhere, with MSVC against
    # CMake's install: the counter on the C API and with the helpers, in
    # MSVC's default C, C11 and C17 (it has no C99 mode), and on
    # mitsuami.hpp as C++20 (and without exceptions), warnings as errors.
    example=$work/msvc
    rm -rf "$example"
    mkdir -p "$example"
    prefix=$(cygpath -m "$work/cmake/prefix")
    # cl takes -flags as well as /flags, which Git Bash would read as paths.
    msvc() {
        name=$1
        shift
        (cd "$example" && cl -nologo -W4 -WX -utf-8 -I"$prefix/include" -Fe:"$name.exe" "$@" \
            "$prefix/lib/mitsuami.lib" >"$name.log" 2>&1) || { cat "$example/$name.log"; fail "$name doesn't build"; }
    }
    cxx="-EHsc -permissive- -Zc:__cplusplus"
    for std in default c11 c17; do
        flag=$( [ $std = default ] || echo "-std:$std" )
        for counter in counter counter_helpers; do
            msvc "$counter-$std" $flag "$(cygpath -m "$root/examples/counter/$counter.c")"
        done
    done
    msvc counter-cpp -std:c++20 $cxx "$(cygpath -m "$root/examples/counter/counter.cpp")"
    msvc counter-noexcept -std:c++20 -EHs-c- -D_HAS_EXCEPTIONS=0 -DMIMI_HPP_NO_EXCEPTIONS -permissive- \
        -Zc:__cplusplus "$(cygpath -m "$root/examples/counter/counter.cpp")"
    echo "ok: the counters build"

    # The wrappers, run. Windows has no display apart from the desktop's,
    # so their windows show there, for the moment before their timer ends
    # them.
    msvc helpers -std:c11 "$(cygpath -m "$root/tests/helpers.c")"
    msvc cxx17 -std:c++17 $cxx "$(cygpath -m "$root/tests/cxx17.cpp")"
    msvc requests -std:c++20 $cxx "$(cygpath -m "$root/tests/requests.cpp")"
    msvc callbacks -std:c++17 $cxx "$(cygpath -m "$root/tests/callbacks.cpp")"
    msvc tweaks -std:c++17 $cxx "$(cygpath -m "$root/tests/tweaks.cpp")"
    msvc embedded -std:c++17 $cxx "$(cygpath -m "$root/tests/embedded.cpp")"
    msvc paths -std:c++17 $cxx "$(cygpath -m "$root/tests/paths.cpp")"
    wrapper_tests="helpers cxx17 requests callbacks tweaks embedded paths"
    if [ $extras = 1 ]; then
        msvc extras_helpers -std:c11 "$(cygpath -m "$root/tests/extras_helpers.c")"
        msvc extras -std:c++17 $cxx "$(cygpath -m "$root/tests/extras.cpp")"
        wrapper_tests="$wrapper_tests extras_helpers extras"
    fi
    for test in $wrapper_tests; do
        PATH="$work/cmake/prefix/bin:$PATH" timeout 60 "$example/$test" || fail "tests/$test failed"
    done
    echo "ok: the wrappers run"
fi

echo "== meson"
meson setup --wipe "$work/meson/build" "$root" --prefix="$work/meson/prefix" --libdir=lib "$meson_extras" \
    "$meson_toolkit" \
    || meson setup "$work/meson/build" "$root" --prefix="$work/meson/prefix" --libdir=lib "$meson_extras" \
        "$meson_toolkit"
meson install -C "$work/meson/build"
check_install "$work/meson/prefix"

PKG_CONFIG_PATH="$work/meson/prefix/lib/pkgconfig" \
    meson setup --reconfigure "$work/meson/pkg-config" "$root/examples/meson" \
    || PKG_CONFIG_PATH="$work/meson/prefix/lib/pkgconfig" meson setup "$work/meson/pkg-config" "$root/examples/meson"
meson compile -C "$work/meson/pkg-config"
run "$work/meson/pkg-config/hello" "$(runtime_dir "$work/meson/prefix")"

# A copy of the example with this checkout as its subproject, and no
# pkg-config file to find, so the fallback is what's tested. On Windows
# the checkout is linked in with a junction: Git Bash's ln -s copies it.
link=$work/meson/subproject-src/example/subprojects/mitsuami
if [ $windows = 1 ] && [ -e "$link" ]; then
    # rmdir takes the junction away without going into it.
    cmd //c rmdir "$(cygpath -w "$link")"
fi
rm -rf "$work/meson/subproject-src"
mkdir -p "$work/meson/subproject-src/example/subprojects" "$work/meson/subproject-src/hello"
cp "$root/examples/meson/meson.build" "$work/meson/subproject-src/example/"
cp "$root/examples/hello/hello.c" "$work/meson/subproject-src/hello/"
mkdir -p "$work/meson/subproject-src/counter"
cp "$root/examples/counter/counter.cpp" "$work/meson/subproject-src/counter/"
if [ $windows = 1 ]; then
    cmd //c mklink //J "$(cygpath -w "$link")" "$(cygpath -w "$root")" >/dev/null
else
    ln -s "$root" "$link"
fi
rm -rf "$work/meson/subproject"
PKG_CONFIG_PATH= meson setup "$work/meson/subproject" "$work/meson/subproject-src/example" \
    --force-fallback-for=mitsuami "-Dmitsuami:${meson_extras#-D}" "-Dmitsuami:${meson_toolkit#-D}"
meson compile -C "$work/meson/subproject"
# Elsewhere the program finds the library through its rpath; on Windows
# the DLL stays in the subproject's build folder.
if [ $windows = 1 ]; then
    run "$work/meson/subproject/hello" "$work/meson/subproject/subprojects/mitsuami"
else
    run "$work/meson/subproject/hello"
fi

echo "all build systems ok"
