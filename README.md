# libmitsuami

mitsuami's C API (`mimi*`) as one shared library, packaged for CMake,
Meson, pkg-config and plain make. The library is the core (mitsuami's
`mitsuami-ffi`), this platform's extensions (`mitsuami-ffi-platform`:
`MIMI_ROP_gtk_native` or `MIMI_ROP_qt_native`, `MIMI_ROP_appkit_native`,
`MIMI_ROP_winui_native` and the GPU surfaces' handles) and, with the
`extras` feature, `MIMI_ROP_extras` from `mitsuami-extras-ffi`. How to
use the API, with an example, is in `mitsuami-ffi`'s README
(`crates/mitsuami-ffi/README.md` in mitsuami), and its design in
`DESIGN.md` beside it.

Building needs Rust (the version in `rust-toolchain.toml`) and a C
compiler. On Linux, the GTK 4 development files. With `kde`, Qt 6 and
Kirigami's.

## What gets installed

| | Linux and the BSDs | macOS | Windows |
|---|---|---|---|
| Library | `libmitsuami.so.<version>`, with `libmitsuami.so.<major>` and `libmitsuami.so` links | `libmitsuami.<major>.dylib` (install name `@rpath/libmitsuami.<major>.dylib`), with a `libmitsuami.dylib` link | `mitsuami.dll` and `mitsuami.lib` |
| Headers | `include/mitsuami/mitsuami.h`, `mitsuami_helpers.h`, a `mitsuami_rop_<name>.h` per extension (every platform's), and `mitsuami_rop_extras.h` with extras | same | same |
| Registry | `share/mitsuami/registry/`: `mimi.xml` and a fragment per extension, for generating bindings | same | same |
| CMake | `lib/cmake/mitsuami/` | same | same |
| pkg-config | `lib/pkgconfig/mitsuami.pc` | same | (none) |

libmitsuami's version is the C API's (`MIMI_CURRENT_API_VERSION`), and
the soname is its major: 1.x is `.so.1`. Breaking the API is a new major
(`.so.2`), so an app keeps loading the API it was built against, and
new functions come with a new minor. On macOS the library's
compatibility version is `<major>.<minor>.0`, so an app won't load a
release older than the one it was built against.

Every platform's extension headers are installed, as Vulkan's are: they
need no platform headers. Which extensions a library holds is asked at
run time, with `mimiEnumerateInstanceExtensionProperties`, and an
extension is enabled by name when the instance is made.

On Windows only CMake is supported so far, and it hasn't been tried there
yet. The DLL is built as `mitsuami.dll`. Don't rename it: its import
library records that name.

Define `MIMI_STATIC` before including the header when linking
statically on Windows. Without it, `MIMI_API` is `dllimport`.

## Using it

The headers are generated from the Rust source by mitsuami-ffi-gen, never
written by hand. `examples/hello/hello.c` is the smallest program: it
prints the library's API version and its extensions. Each folder in
`examples/` builds it one way.

### The helpers

`mitsuami/mitsuami_helpers.h` is C over the API, generated here from the
registry when the library is built (`gen/helpers.rs`). It keeps no
state, so its helpers mix with the `mimi*` calls one line at a time:

```c
MimiNode window = mimiWindow(app->instance, "Counter", .size = {320, 0},
                             .sizing = MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT);
MimiNode column = mimiColumn(window, .gap = mimiLengthSpacing(MIMI_SPACING_MD),
                             .padding = mimiEdgesAll(mimiLengthSpacing(MIMI_SPACING_LG)));
app->label = mimiText(column, "Not clicked yet");
mimiButton(column, "Click me", app);
```

- A constructor per kind of node (`mimiButton`, `mimiWindow`,
  `mimiScrollView`…), and `mimiColumn` and `mimiRow`. It takes the parent
  (a window, the instance), then its create info's fields and its
  layout's, in order or by name, and gives the node or
  `MIMI_NULL_HANDLE`: the debug messenger says why. Every layout field
  that isn't zero is set; change a layout later with `mimiSetLayout`.
- A setter per property, taking its type: `mimiSetLabel(button, "Save")`,
  `mimiSetButtonRole(button, MIMI_BUTTON_ROLE_CANCEL)`, and
  `mimiSetTextf(label, MIMI_TEXT_PROPERTY_TEXT, "Clicked %u times", n)`.
  Where two families name a property alike, the text one keeps the name
  and the other takes its family's: `mimiSetValue`, `mimiSetValueNumber`.
- A cast per event: `mimiEventAsClicked(event)` is the event as a
  `const MimiEventDataClicked *`, or `NULL` when it's another.
- The two-call functions in one: `mimiGetLanguageAlloc(instance)` gives a
  string, `mimiEnumerateChildrenAlloc(node, &count)` an array, for the app
  to `free`.
- Menu items: `MIMI_MENU_ITEM(1, "Open", .shortcut = ...)`,
  `MIMI_MENU_SEPARATOR`, `MIMI_MENU_SUBMENU("Recent")` and
  `MIMI_MENU_SUBMENU_END`.

It's C99 (compound literals, which C++ doesn't have). `examples/counter/`
has the counter on the API alone and with the helpers.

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
find_package(mitsuami 1.0 REQUIRED)
target_link_libraries(app PRIVATE mitsuami::mitsuami)
```

Options are `MITSUAMI_EXTRAS`, `MITSUAMI_KDE` and `MITSUAMI_CARGO_PROFILE`
(default `release`). `MITSUAMI_REGISTRY_DIR` is the registry's folder. In-tree builds get an rpath to the staged library, so
the app runs from its build folder.

### Meson

```sh
meson setup build -Dextras=true
meson install -C build
```

As a subproject, put a checkout in `subprojects/mitsuami` and ask for
`dependency('mitsuami')`. The subproject registers itself with
`meson.override_dependency`. The registry's folder is the dependency's
`registrydir` variable, as it is `mitsuami.pc`'s. Options are `extras`, `kde` and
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
`add_subdirectory` and FetchContent, and Meson as a subproject. It builds
the counters as strict C99 and C11. It also
checks the soname, the links, the headers, the registry, the extensions
the library lists, and that every version matches `Cargo.toml`, the API
version the library reports included.

## License

MIT or Apache-2.0, at your option.
