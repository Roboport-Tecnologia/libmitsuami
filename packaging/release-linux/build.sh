#!/bin/sh
# In the container: builds /src into /out, and checks what it needs. Run by
# packaging/release-linux.sh.
set -eu

fail() {
    echo "FAIL: $*" >&2
    exit 1
}
# The newest version of $1 (Qt_6. or GLIBC_2.) that the library asks for.
needs() {
    grep -aoE "$1[0-9]+" "$lib" | sort -V | tail -n 1
}

cd /src
name=libmitsuami-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)-linux-$(uname -m)
make install STAGE=/build/stage CARGO_DIR=/build/cargo PREFIX=/usr/local DESTDIR="/build/$name"
prefix=/build/$name/usr/local
lib=$prefix/lib/libmitsuami.so

# It runs here, on both toolkits: hello says which.
cc -o /build/hello examples/hello/hello.c -I"$prefix/include" -L"$prefix/lib" -lmitsuami
for toolkit in gtk kirigami; do
    said=$(MITSUAMI_BACKEND=$toolkit QT_QPA_PLATFORM=offscreen LD_LIBRARY_PATH="$prefix/lib" /build/hello)
    expected=$([ $toolkit = gtk ] && echo gtk || echo qt)
    echo "$said" | grep -qx "toolkit $expected" || fail "MITSUAMI_BACKEND=$toolkit: hello says $said"
    echo "$said" | grep -q '^MIMI_ROP_extras ' || fail "no MIMI_ROP_extras: hello says $said"
done
qt=$(needs 'Qt_6\.')
[ -n "$qt" ] || fail "no Qt version in $lib: is the shim in it?"
[ "$(printf '%s\n' "$qt" Qt_6.8 | sort -V | tail -n 1)" = Qt_6.8 ] || fail "the shim needs $qt"

tar -C /build --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$SOURCE_DATE_EPOCH" \
    -cJf "/out/$name.tar.xz" "$name"
echo "$name.tar.xz: needs $qt, $(needs 'GLIBC_2\.')"
