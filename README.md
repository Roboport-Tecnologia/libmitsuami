# libmitsuami

mitsuami's C ABI as one shared library, packaged for CMake, Meson,
pkg-config and plain make. The functions come from mitsuami's
`mitsuami-ffi` crate, and with the `extras` feature from
`mitsuami-extras-ffi` too. This repository only builds them into
`libmitsuami` and installs it. How to use the functions, with an
example, is in `mitsuami-ffi`'s README (`crates/mitsuami-ffi/README.md`
in mitsuami).

Building needs Rust (the version in `rust-toolchain.toml`) and a C
compiler. On Linux, the GTK 4 development files. With `kde`, Qt 6 and
Kirigami's.

## What gets installed

| | Linux and the BSDs | macOS | Windows |
|---|---|---|---|
| Library | `libmitsuami.so.<version>`, with `libmitsuami.so.<major>` and `libmitsuami.so` links | `libmitsuami.<major>.dylib` (install name `@rpath/libmitsuami.<major>.dylib`), with a `libmitsuami.dylib` link | `mitsuami.dll` and `mitsuami.lib` |
| Headers | `include/mitsuami/mitsuami.h`, and `mitsuami_extras.h` with extras | same | same |
| CMake | `lib/cmake/mitsuami/` | same | same |
| pkg-config | `lib/pkgconfig/mitsuami.pc` | same | (none) |

The soname is the major version, which is the ABI's. Every 0.x release
is `.so.0`, and its ABI may still change between them. From 1.0 on, an
ABI break is a new major (`.so.1`, `.so.2`), so an app keeps loading
the ABI it was built against, and new functions come with a new minor.
On macOS the library's compatibility version is `<major>.<minor>.0`, so
an app won't load a release older than the one it was built against.

On Windows only CMake is supported so far, and it hasn't been tried there
yet. The DLL is built as `mitsuami.dll`. Don't rename it: its import
library records that name.

Define `MITSUAMI_STATIC` before including the header when linking
statically on Windows. Without it, `MITSUAMI_API` is `dllimport`.

## Using it

The header is generated from the Rust source by cbindgen, never written by
hand. `examples/hello/hello.c` is the smallest program, and each folder in
`examples/` builds it one way.

### CMake

As a subproject, from a checkout or with FetchContent:

```cmake
add_subdirectory(libmitsuami)            # or FetchContent_MakeAvailable(mitsuami)
target_link_libraries(app PRIVATE mitsuami::mitsuami)
mitsuami_copy_runtime(app)               # puts the DLL next to app on Windows
```

Installed:

```sh
cmake -S . -B build -DMITSUAMI_EXTRAS=ON
cmake --build build
cmake --install build --prefix /usr/local
```

```cmake
find_package(mitsuami 0.1 REQUIRED)
target_link_libraries(app PRIVATE mitsuami::mitsuami)
```

Options are `MITSUAMI_EXTRAS`, `MITSUAMI_KDE` and `MITSUAMI_CARGO_PROFILE`
(default `release`). In-tree builds get an rpath to the staged library, so
the app runs from its build folder.

### Meson

```sh
meson setup build -Dextras=true
meson install -C build
```

As a subproject, put a checkout in `subprojects/mitsuami` and ask for
`dependency('mitsuami')`. The subproject registers itself with
`meson.override_dependency`. Options are `extras`, `kde` and
`cargo_profile`. Linux, the BSDs and macOS only for now.

### make and pkg-config

```sh
make EXTRAS=1
make install PREFIX=/usr/local           # DESTDIR works too
cc app.c $(pkg-config --cflags --libs mitsuami)
```

GNU make, on Linux, the BSDs and macOS.

## Testing the packaging

```sh
tests/build-systems.sh            # and again with --extras
```

It builds and installs the library with make, CMake and Meson into a
scratch folder. Then it builds `hello` all six ways and runs each one:
make and Meson through pkg-config, CMake through `find_package`,
`add_subdirectory` and FetchContent, and Meson as a subproject. It also
checks the soname, the links, the headers and that every version matches
`Cargo.toml`.

## License

MIT or Apache-2.0, at your option.
