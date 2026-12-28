# libmitsuami

Native desktop apps in C and C++.
[mitsuami](https://github.com/Roboport-Tecnologia/mitsuami) shows one UI with
each platform's own controls: AppKit on macOS, WinUI 3 on Windows, and GTK 4
or KDE's Kirigami on Linux. It's written in Rust, and libmitsuami is its C API
as one shared library, with C and C++ wrappers, for CMake, Meson, pkg-config
and make.

It's for C and C++ apps, and for bindings to other languages. C#, Python and
Go have theirs: [mitsuamia](https://github.com/Roboport-Tecnologia/mitsuamia),
[pymitsuami](https://github.com/Roboport-Tecnologia/pymitsuami) and
[gomitsuami](https://github.com/Roboport-Tecnologia/gomitsuami). In Rust, use
mitsuami itself.

<!-- 3.0: status, and every "c-api" link below. -->
**Status:** not released. You build it from this repository, which takes
mitsuami from its `c-api` branch until mitsuami 3.0.0 is out, and that has no
date yet. The API can still change until then.
[Where it has run](#where-it-has-run) says what is tested.

There are three ways to write an app, from the most convenient to the raw API:

| Header | For |
|---|---|
| `mitsuami/mitsuami.hpp` | C++17, header-only, in the namespace `mimi`: a class per kind of node, lambdas for events, `enum class`es, exceptions, and in C++20 coroutines for requests. It's the CMake component and pkg-config module `mitsuami++`. |
| `mitsuami/mitsuami_helpers.h` | C99 over the API: a constructor per kind of node with named arguments, a setter per property, a cast per event, the two-call functions in one. They keep no state, so they mix with the `mimi*` calls line by line. |
| `mitsuami/mitsuami.h` | The C API itself (`mimi*`), designed after Vulkan's: create infos, handles, result codes, events. For bindings to other languages and anything the wrappers don't cover. |

The wrappers are generated here from the API's registry, so they cover
every call, extensions' included, and stay in step with it.

A counter in C++20:

```cpp
#include <mitsuami/mitsuami.hpp>
#include <string>

int main() {
  mimi::App app{{.id = "com.example.Counter", .name = "Counter"}};
  unsigned clicks = 0;
  app.onReady([&] {
    auto window = app.window({.title = "Counter", .size = {320, 0}});
    auto column = window.addColumn(mimi::Layout{}.gap(mimi::Spacing::eMd));
    auto label = column.addText("Not clicked yet");
    column.addButton("Click me").onClicked([&clicks, label] {
      label.setText("Clicked " + std::to_string(++clicks) + " times");
    });
  });
  return app.run();
}
```

`examples/counter/` has this counter written all three ways. In C++17 the
create infos take chained setters instead of `.title = …`
([C++](#c)).

## libmitsuami, not mitsuami-ffi

The API is implemented in Rust, in mitsuami's `mitsuami-ffi` crate (and
`mitsuami-ffi-platform`, each platform's extensions). Those are Rust
crates, not libraries a C program can link, and their headers are the raw
API only. Build against libmitsuami instead: it builds them into one
library, the only copy of mitsuami in the process (two would be two
cores), gives it a soname and version, generates the C and C++ wrappers,
and installs it all. For what each call means, read `mitsuami-ffi`'s
[README](https://github.com/Roboport-Tecnologia/mitsuami/blob/c-api/crates/mitsuami-ffi/README.md)
(the getters, listeners, plug-ins, fragments, windows and lengths) and its
design in
[`DESIGN.md`](https://github.com/Roboport-Tecnologia/mitsuami/blob/c-api/crates/mitsuami-ffi/DESIGN.md)
beside it, on mitsuami's `c-api` branch until it's released.

## Getting started

You need Rust, through [rustup](https://rustup.rs), which picks the version in
`rust-toolchain.toml`, a C compiler, and CMake 3.21, Meson 1.1 or GNU make.
Each platform also needs:

| Platform | To build | To run |
|---|---|---|
| Linux | The development files of GTK 4.10, libadwaita 1.4 and Qt 6.5, or later: Qt Quick Controls and Widgets included, and Qt's private headers where a distribution packages them apart. The `gtk` [variant](#toolkits) needs no Qt. | GTK 4 and libadwaita. On Kirigami, Qt, Kirigami 6.13 or later and `qqc2-desktop-style` too. |
| macOS | Xcode's command line tools | macOS 11 or later |
| Windows | Visual Studio's C++ tools (MSVC), from a developer prompt | The Windows App Runtime 2.4 or later, and Windows 11 24H2, or Windows 10 1809 for an app packaged as MSIX |

`packaging/release-linux/Containerfile` has the Linux packages by their Debian
13 names.

```sh
git clone https://github.com/Roboport-Tecnologia/libmitsuami
cd libmitsuami
cmake -S . -B build
cmake --build build
cmake --install build --prefix /usr/local   # or a folder of yours, given to the app as CMAKE_PREFIX_PATH
```

Then, in the app's `CMakeLists.txt`:

```cmake
find_package(mitsuami 1.0 REQUIRED COMPONENTS mitsuami++)
target_link_libraries(app PRIVATE mitsuami::mitsuami++)   # C: mitsuami::mitsuami
target_compile_features(app PRIVATE cxx_std_20)           # for the counter above
```

Meson, make and pkg-config, and CMake as a subproject, are under
[Building with it](#building-with-it).

## Toolkits

The library is built for the platform's toolkits (on Linux `gtk-kde`,
elsewhere WinUI 3 or AppKit) unless the packaging's toolkit option names a
variant (CMake's `MITSUAMI_TOOLKIT`, Meson's `toolkit`, make's `TOOLKIT`):

| Variant | Toolkits | Chosen |
| --- | --- | --- |
| `gtk-kde` (Linux's default) | GTK 4, and Kirigami loaded as the app starts | Kirigami in a KDE session where it can run, else GTK |
| `gtk` | GTK 4 | always |
| `kde` | Qt Quick and Kirigami | always |
| `win32` | Win32 | always |
| `win32-fallback` | WinUI 3 and Win32 | as the app starts: WinUI where its runtime runs, else Win32 |

A variant is the same library, with one core, the same soname and the same
C API, so it replaces the default one: a distribution ships the one it
wants. `MITSUAMI_BACKEND` (`gtk`, `kirigami`, `winui`, `win32`) picks in a
library that has both. An app that doesn't work well on one leaves it out:
a `MimiToolkitSelectionInfo` chained to its create info lists those it
allows (`mimi::ToolkitSelectionInfo` and `mimi::ToolkitFlagBits` in C++),
and the library chooses among those, `MITSUAMI_BACKEND` too. It fails with
`MIMI_ERROR_FEATURE_UNSUPPORTED` when none can run, so the list names every
toolkit of every platform the app ships on. `mimiGetToolkit` says which an app
runs on, and each toolkit's native extension refuses its calls when the other
runs. CMake's `MITSUAMI_KDE` and Meson's and make's `kde` are the `kde` variant.

Where WinUI can't run ([what it needs](#getting-started)), Windows'
default library refuses to start and says why, and `win32-fallback` runs on
Win32. That variant is an app's own choice, for one known to work on Win32
too: nothing tells whether an app uses what only WinUI has, so falling back
could run it broken. A package that carries the library for any app should
carry the default one.

`gtk-kde` links GTK 4 and libadwaita, not Qt. Its Kirigami shim, a library
of its own linked against Qt, is carried inside it and loaded as an app
starts on Kirigami. In a KDE session the app runs on Kirigami where Qt's
libraries load and Kirigami's QML modules and KDE's style
(`qqc2-desktop-style`) are installed. Elsewhere it runs on GTK, and in KDE
it warns why ("running on GTK, as Kirigami can't run here: …"). There are no
distribution packages yet. Whoever makes them can package one build two ways:

| Package | Depends on | Conflicts with |
| --- | --- | --- |
| `libmitsuami` | GTK 4, libadwaita | `libmitsuami-with-kirigami` |
| `libmitsuami-with-kirigami` | GTK 4, libadwaita, Qt 6 (Core, Gui, Qml, Quick, QuickControls2, Widgets, DBus), Kirigami, `qqc2-desktop-style` | `libmitsuami` |

They hold the same files: `libmitsuami` runs on Kirigami in KDE wherever
Qt and Kirigami happen to be installed, and `libmitsuami-with-kirigami`
makes sure they are.

The shim needs a Qt no older than the minor version it was built against. One
built against Qt 6.12 doesn't load on Qt 6.8, and the app runs on GTK there.
Build a library meant for several distributions against the oldest Qt it
should run on:
`packaging/release-linux.sh` does, in a Debian 13 container (it needs
podman), and leaves an install as
`target/release-linux/out/libmitsuami-<version>-linux-<arch>.tar.xz`. That
library needs glibc 2.34, and Qt 6.8 to run on Kirigami.

## What the library holds

The core (`mitsuami-ffi`) and this platform's extensions
(`mitsuami-ffi-platform`). Those are a native extension for each toolkit it's
built with (`MIMI_ROP_gtk_native`, `MIMI_ROP_qt_native`,
`MIMI_ROP_appkit_native`, `MIMI_ROP_winui_native`, `MIMI_ROP_win32_native`),
the GPU surfaces' handles (`MIMI_ROP_wayland_surface`, `MIMI_ROP_xlib_surface`,
`MIMI_ROP_xcb_surface`, `MIMI_ROP_appkit_surface`, `MIMI_ROP_win32_surface`)
and `MIMI_ROP_testing`, with which a test drives an app as its user would.
That's all the library holds.

Every other extension is a plug-in: a library of its own, written on the
C API alone, which libmitsuami loads as an app runs, from the folders of
`MIMI_EXTENSION_PATH` and then from `mitsuami/extensions` beside itself
(`lib/mitsuami/extensions`; on Windows `bin/mitsuami/extensions`, with
the DLL). A setuid or setgid program, or an elevated one on Windows,
ignores `MIMI_EXTENSION_PATH`, saying so on stderr, and loads only those
beside the library. Installing one is putting its file there, and taking it out is
removing it: libmitsuami isn't rebuilt, and an app asks which extensions
there are (`mimiEnumerateInstanceExtensionProperties`) and enables those
it needs. An app that ships a plug-in elsewhere loads it itself
(`mimiLoadExtensionLibrary`).

`MIMI_ROP_extras`,
[mitsuami-extras](https://github.com/Roboport-Tecnologia/mitsuami-extras)'
widgets, is one, from `mitsuami-extras-ffi`. It's built with libmitsuami and
installed beside it by default, with its header and wrappers, so an install
has it unless it's turned off (`MITSUAMI_EXTRAS=OFF`, `-Dextras=false`, `make
EXTRAS=0`, Cargo's `--no-default-features`), or whoever packages
libmitsuami puts `mitsuami/extensions/libmitsuami_extras.so` in a package
of its own. [bemtvi](https://github.com/bemtvi/bemtvi)'s editor
(`MIMI_BTV_editor`, `libmimi_btv`) is another, which bemtvi ships.

## What gets installed

| | Linux and the BSDs | macOS | Windows |
|---|---|---|---|
| Library | `libmitsuami.so.<version>`, with `libmitsuami.so.<major>` and `libmitsuami.so` links | `libmitsuami.<major>.dylib` (install name `@rpath/libmitsuami.<major>.dylib`), with a `libmitsuami.dylib` link | `bin/mitsuami.dll`, and its import library `lib/mitsuami.lib` |
| Headers | `include/mitsuami/mitsuami.h` and a `mitsuami_rop_<name>.h` per extension (every platform's, and extras' unless it's off); the wrappers generated for them: `mitsuami_helpers.h`, `mitsuami.hpp` (the `mitsuami++` component), an extension's `mitsuami_rop_<name>_helpers.h` where it makes nodes or sends events, and its `mitsuami_rop_<name>.hpp` where it makes nodes, sends events, has enums or sets a callback on a node | same | same |
| Plug-ins | `lib/mitsuami/extensions/libmitsuami_extras.so`, unless extras is off: where the library looks for any | `lib/mitsuami/extensions/libmitsuami_extras.dylib` | `bin/mitsuami/extensions/mitsuami_extras.dll` |
| Registry | `share/mitsuami/registry/`: `mimi.xml` and a fragment per extension, for generating bindings | same | same |
| CMake | `lib/cmake/mitsuami/` | same | same |
| pkg-config | `lib/pkgconfig/mitsuami.pc` and `mitsuami++.pc` | same | same |
| Licences | `share/licenses/mitsuami/`: libmitsuami's, and `THIRD-PARTY-NOTICES.txt` ([License](#license)) | same | same |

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

On Windows, CMake and Meson build it with MSVC; the Makefile is for
Unix. The DLL goes in `bin`, as a program finds it next to itself or on
`PATH`. It's built as `mitsuami.dll`. Don't rename it: its import library
records that name.

libmitsuami is only ever a shared library. `MIMI_STATIC`, which the header
reads on Windows, is for a library of your own that links the C API in
statically: without it, `MIMI_API` is `dllimport`.

## Where it has run

[The packaging test](#testing-the-packaging) builds and installs the library
with each build system, builds programs against the installs and runs them. It
last passed, with and without extras:

| Platform | Toolkits | When |
|---|---|---|
| Linux (Arch, Qt 6.12) | GTK and Kirigami | 2026-12-28, at `2d8e719` |
| macOS 26.7 (Apple M1) | AppKit | 2026-12-28, at `7064ea4` |
| Windows 11 (build 26300, Visual Studio 2022) | WinUI and Win32 | 2026-12-28, at `bbdf479` |

The library `packaging/release-linux.sh` builds has also run pymitsuami's tests
on Fedora 42, 43 and 45 and Debian 13 (2026-12-28, at `677523e`). One test
fails, on Debian 13's Kirigami: a sidebar folded away in a narrow window still takes
a key. The BSDs haven't been tried.

## The wrappers

`mitsuami.h` and the extensions' headers are generated from the Rust
source by mitsuami-ffi-gen, and the wrappers from the registry here;
none is written by hand. `examples/hello/hello.c` is the smallest
program: it prints the library's API version, its toolkit and its
extensions. The folders of `examples/` named after a build system build it
that way.

### The helpers

`mitsuami/mitsuami_helpers.h` is C over the API, generated here from the
registry when the library is built (`gen/src/helpers.rs`). It keeps no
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
  `mimiScrollView`…), and `mimiColumn` and `mimiRow`, and one per other
  handle a create call makes: `mimiTimer(instance, 500, .flags = …)`. It takes the parent
  (a window, the instance), then its create info's fields and its
  layout's, in order or by name, and gives the node or
  `MIMI_NULL_HANDLE`: the debug messenger says why. Every layout field
  that isn't zero is set (the grid cell, the aspect ratio and
  `justifySelf` among them).
- Layout one field at a time: `mimiSetHidden(node, MIMI_TRUE)`,
  `mimiSetGrow`, `mimiSetWidth`, `mimiSetAspectRatio`…, one per field
  with a mask bit of its own (`position` and `inset` share one, as a
  grid's tracks and their count do: set those with `mimiSetLayout`).
- A setter per property, taking its type: `mimiSetLabel(button, "Save")`,
  `mimiSetButtonRole(button, MIMI_BUTTON_ROLE_CANCEL)`, and
  `mimiSetTextf(label, MIMI_TEXT_PROPERTY_TEXT, "Clicked %u times", n)`.
  Where two families name a property alike, the text one keeps the name
  and the other takes its family's: `mimiSetValue`, `mimiSetValueNumber`.
- A cast per event: `mimiEventAsClicked(event)` is the event as a
  `const MimiEventDataClicked *`, or `NULL` when it's another.
- The two-call functions in one: `mimiGetLanguageAlloc(instance)` gives a
  string, `mimiEnumerateChildrenAlloc(node, &count)` and
  `mimiGetRowSelectionAlloc(list, &count)` an array, for the app to `free`.
- Menu items: `MIMI_MENU_ITEM(1, "Open", .shortcut = ...)`,
  `MIMI_MENU_SEPARATOR`, `MIMI_MENU_SUBMENU("Recent")` and
  `MIMI_MENU_SUBMENU_END`; a sidebar's `MIMI_SIDEBAR_ITEM("Button",
  .icon = "button")` and `MIMI_SIDEBAR_SECTION("Controls", items, count)`.

It's C99 (compound literals, which C++ doesn't have).

Each extension that makes nodes or sends events has its helpers in a
header of its own, `mitsuami/mitsuami_<extension>_helpers.h`, generated
from its registry fragment: a constructor per call that makes a node, and
a cast per event of its own (`mimiEventAsEditorExitedBTV`), which spares a
`switch` on values that aren't `MimiStructureType`'s. Extras' makes
`mimiTextAreaROP` and `mimiFieldWithErrorROP`:

```c
MimiNode area;
MimiNode notes = mimiTextAreaROP(column, "Notes", .area = &area, .grow = 1);
mimiSetTextAreaValueROP(notes, "Some text");
```

They take their call from `mimiGetInstanceProcAddr`, so an app built with
them still loads against a library without the extension, and gets
`MIMI_NULL_HANDLE` there. The extension has to be enabled when the
instance is made, as for any call of its.

### C++

`mitsuami/mitsuami.hpp` is to the C API what Vulkan-Hpp is to Vulkan:
header-only C++17, generated from the registry as the helpers are
(`gen/src/hpp.rs`), in the namespace `mimi`. The examples here are C++20, for
its designated initialisers (`.title = …`).

```cpp
mimi::App app{{.id = "com.example.Counter", .name = "Counter"}};
unsigned clicks = 0;
app.onReady([&] {
    auto window = app.window({.title = "Counter", .size = {320, 0}});
    auto column = window.addColumn(mimi::Layout{}.gap(mimi::Spacing::eMd));
    auto label = column.addText("Not clicked yet");
    column.addButton("Click me").onClicked([&clicks, label] {
        label.setText("Clicked " + std::to_string(++clicks) + " times");
    });
});
return app.run();
```

- `mimi::App` owns the instance and its event callback. Neither copied
  nor moved, it keeps each node's handlers until the node's
  `NODE_DESTROYED`. A handler takes the event (`const mimi::ClickedEvent &`)
  or nothing. `app.on<E>(f)` hears every `E`.
- A class per kind of node (`mimi::Button`, `mimi::ScrollView`…), with
  that kind's setters and events only, so a property its kind doesn't take
  doesn't compile. Nodes are handles that own nothing, copied freely.
  A node that holds children has a method per kind it can make in it:
  `column.addButton("Save")`, `window.addColumn(layout)`, `row.addList(f)`,
  and `addRow` and `addColumn`, as the C helpers' `mimiRow` and
  `mimiColumn`. A leaf has none, so `button.addText(...)` doesn't compile.
  `node.add<T>(...)` makes any kind, an extension's class too, and in a
  node whose kind is known only when it runs.
- The calls that take a node are methods of the kinds that take them, as
  the registry says (`kinds=`): `list.setRows({1, 2, 3})`,
  `tree.setTreeRoots(...)`, `window.centerWindow()`, `list.rowSelection()`,
  and on every node `parent()`, `children()`, `nodeFrame()` and
  `isNodeValid()`. A getter gives its value (a yes or no as a `bool`),
  an array also takes a vector, and a node a `mimi::Node`. A node a call
  always makes of one kind has that kind's class:
  `scrollView.content()` is a `mimi::Container`. A call that takes an enum
  whose values each name their kinds has a method per value on those kinds'
  classes: `menuButton.setButtonMenu(items)` on menu and split buttons,
  `node.setContextMenu(items)` on any (`mimiSetMenu`'s `MimiMenuTarget`).
- The calls that take the instance are the App's methods, made the same
  way: `app.setLanguage("pt")`, `app.language()`, `app.translate(...)`,
  `app.setTray(info)`, `app.platformMetrics()`, `app.instanceTime()`,
  `app.workArea(window)`. Not those that take a callback (listeners,
  posted callbacks): the App owns the instance's, and `app.on<E>(f)`
  hears what a listener would.
- `enum class` for enums, each value after an `e` as in Vulkan-Hpp
  (`mimi::Spacing::eMd`, `mimi::Result::eSuccess`), so platform macros
  such as X11's `Success` and `None` can't meet them; `mimi::Flags` for
  masks. The create infos fill
  their own `type`: designated initialisers in C++20, chained setters
  (`WindowCreateInfo().setTitle("Counter")`) in C++17.
- `mimi::Layout` names each field it's given in the mask, so it's exact
  for a change as for a new node.
- Paths are `std::filesystem::path`: `fileIcon.setFile(dir)`,
  `list.setRowFiles(rows, paths)`, `window.captureWindow(path)`, and
  `mimi::paths(dropped)` for an event's. The C API takes and gives them in
  the platform's own encoding (on Unix their bytes, on Windows WTF-8);
  `mimi::toApiPath` and `mimi::fromApiPath` convert, for a create info's
  path fields, whose string must outlive the struct.
- The calls that take nothing are functions of the namespace:
  `mimi::getToolkit()` (a `mimi::Toolkit`: which toolkit the app runs on,
  to pick icon names by) and `mimi::getApiVersion()`. So are
  the C API's helpers, with its enums: `mimi::lengthPercent(50)`,
  `mimi::lengthSpacing(mimi::Spacing::eMd)`,
  `mimi::colorSemantic(mimi::SemanticColor::eAccent)`.
- `mimi::Timer`, from `app.timer(ms, f)`, stops when it's destroyed.
- Lists, tables and trees build their rows with a lambda, and a drawn
  widget draws with one on a `mimi::Canvas`. The App keeps each until its
  node is destroyed:

  ```cpp
  auto list = column.addList([](mimi::Node row, MimiRowKey key) {
      row.add<mimi::Text>("Row " + std::to_string(key));
  });
  auto drawn = column.addDrawn([color](mimi::Canvas canvas, MimiExtent2Df size) {
      canvas.drawRect({{0, 0}, {size.width, size.height}}, 4, color, 0);
  }, mimi::DrawnCreateInfo().setSize({64, 64}));
  ```

  An exception thrown by one ends the loop, and `run()` throws it.
- Embedded, for a host that owns the loop: make the App from an
  `InstanceCreateInfo` with `mimi::InstanceCreateFlagBits::eEmbedded`.
  A host with a loop of its own calls `pumpEvents(timeout)` in it until
  `ended()`; a GTK, Qt or AppKit app calls nothing, its own loop turns the
  instance. A handler's exception ends the app, as in `run()`, and
  `pumpEvents()` throws it (or `exception()` gives it). WinUI can't embed.

  ```cpp
  mimi::App app(mimi::InstanceCreateInfo()
                    .setFlags(mimi::InstanceCreateFlagBits::eEmbedded)
                    .setApplicationInfo({.id = "com.example.Game", .name = "Game"}));
  while (!app.ended()) {
      app.pumpEvents();  // nothing ready: returns at once
      renderFrame();
  }
  ```
- A call that makes a request takes a handler for its one answer, and
  gives a `mimi::Request` to `cancel()`:
  `app.showAlert(info, [](const mimi::AlertAnsweredEvent &answer) {...})`.
  In C++20 it's awaitable without the handler, in any coroutine, and
  `.withRequest(request)` gives its handle out to cancel it from elsewhere;
  `mimi::Task` is one a handler can start, and an exception escaping it
  ends the loop and `run()` throws it:

  ```cpp
  app.onReady([&]() -> mimi::Task {
      mimi::ClipboardTextReceivedEvent text = co_await app.requestClipboardText();
      if (text.outcome == MIMI_REQUEST_OUTCOME_COMPLETED)
          label.setText(text.text);  // valid until the coroutine next suspends
  });
  ```
- A failed call throws `mimi::Error`, with its result. Define
  `MIMI_HPP_NO_EXCEPTIONS` and it returns the `mimi::Result` instead, a
  failed create gives a null node, and the debug messenger says why. An
  exception thrown by a handler ends the loop and `run()` throws it.

Each extension that makes nodes, sends events, has enums of its own or
sets a callback on a node has them in a header of its own,
`mitsuami/mitsuami_<extension>.hpp`: its enums and flags, an alias per
event (for `on<E>`), a class per call that makes a node, whose base is the
class of the kind it makes, and a type per call that sets a callback on a
node. The
calls the registry says take that node are its methods (its requests with
a handler or awaited, its paths as `std::filesystem::path`), and the
events only its nodes send are its handlers: `editor.onEditorExited(f)`.
Extras' has `mimi::TextAreaROP` and `mimi::FieldWithErrorROP`:

```cpp
mimi::App app{{.id = "com.example.Notes"}, mimi::App::printMessage, {MIMI_ROP_EXTRAS_EXTENSION_NAME}};
// …
auto notes = column.add<mimi::TextAreaROP>(mimi::TextAreaCreateInfoROP{.placeholder = "Notes"},
                                           mimi::Layout{}.grow(1));
notes.setTextAreaValue("Some text");
```

A platform's tweak is one of those: `node.set<T>(f)` sets it on any node,
with a lambda taking the node and the native object, as the C callback
gives it (a `void *`: GTK's `GtkWidget *`, Qt's `QObject *`, WinUI's
`IInspectable *`, Win32's `HWND`, AppKit's `NSView *`). The App keeps the
lambda until the node is destroyed, as a row builder; a later `set`
replaces it and frees the one before, and `node.set<T>()` takes it away.
It runs while the platform changes the tree, so it may make no mimi calls:

```cpp
mimi::App app{{.id = "com.example.Tweaked"}, mimi::App::printMessage, {MIMI_ROP_GTK_NATIVE_EXTENSION_NAME}};
// …
button.set<mimi::GtkTweakROP>([](mimi::Node, void *widget) {
    gtk_widget_add_css_class(static_cast<GtkWidget *>(widget), "suggested-action");
});
```

Their calls come from `mimiGetInstanceProcAddr`, so without the extension
a call fails with `Result::eErrorFunctionUnsupported` rather than the app
failing to load. Make one with `column.add<mimi::TextAreaROP>(...)`: an
extension's classes can't be named methods of the core's (`addTextArea`)
without the core's header knowing the extension. Link
`mitsuami::mitsuami++` in CMake
(`find_package(mitsuami COMPONENTS mitsuami++)` once installed), or ask
pkg-config or Meson for `mitsuami++`. It's installed as a CMake component
of its own, `mitsuami++`, so a distribution may package it apart.

`examples/counter/` has the counter written each way: on the API alone,
with the helpers, and in C++.

## Building with it

### CMake

As a subproject, from a checkout or with FetchContent:

```cmake
add_subdirectory(libmitsuami)            # or FetchContent_MakeAvailable(mitsuami)
target_link_libraries(app PRIVATE mitsuami::mitsuami)
mitsuami_copy_runtime(app)               # puts the DLL next to app on Windows
```

On Windows, `mitsuami_copy_runtime` also copies the plug-ins
(`mitsuami/extensions`) next to the program, so it finds them as the
library does.

Installed:

```sh
cmake -S . -B build
cmake --build build
cmake --install build --prefix /usr/local
```

```cmake
find_package(mitsuami 1.0 REQUIRED)
target_link_libraries(app PRIVATE mitsuami::mitsuami)
```

Options are `MITSUAMI_EXTRAS` (default `ON`), `MITSUAMI_TOOLKIT` and
`MITSUAMI_CARGO_PROFILE` (default `release`). `MITSUAMI_REGISTRY_DIR` is
the registry's folder. In-tree builds get an rpath to the staged
library, so the app runs from its build folder.

### Meson

```sh
meson setup build
meson install -C build
```

On Windows, give it a prefix only administrators can write:
`meson setup build --prefix "C:\Program Files\mitsuami"`. Meson's default
there is a drive's root, `C:\`, where any user may write the folders it makes,
and so replace the DLL or add a plug-in the library loads. Meson warns.
CMake's default, `C:\Program Files\mitsuami`, is already protected. On
Unix, the installs' folders are 755 whatever the umask, and the library
refuses plug-ins in folders others can write.

As a subproject, put a checkout in `subprojects/mitsuami` and ask for
`dependency('mitsuami')`. The subproject registers itself with
`meson.override_dependency`. The registry's folder is the dependency's
`registrydir` variable, as it is `mitsuami.pc`'s. Options are `extras` (default `true`),
`toolkit` and `cargo_profile`. On Windows, a program built with the subproject finds
the DLL in the subproject's build folder only with that folder on `PATH`.

### make and pkg-config

```sh
make
make install PREFIX=/usr/local           # DESTDIR works too
cc app.c $(pkg-config --cflags --libs mitsuami)
```

GNU make, on Linux, the BSDs and macOS.

## The wrappers for a library of your own

A library with extensions of its own (`mitsuami_ffi::extensions!`) can't
be libmitsuami, but it gets the same wrappers, its extensions' included,
from `libmitsuami-gen`, the crate in `gen/` that libmitsuami's files
(`files/build.rs`) use. In its build script:

```toml
[build-dependencies]
libmitsuami-gen = { git = "https://github.com/Roboport-Tecnologia/libmitsuami" }
```

```rust
// mimi.xml first, then each extension's fragment (DEP_<LINKS>_REGISTRY).
let registry = [core.join("mimi.xml"), mine.join("mimi_acme_charts.xml")];
let paths: Vec<&Path> = registry.iter().map(PathBuf::as_path).collect();
let files = libmitsuami_gen::generate(&paths);
let date = libmitsuami_gen::newest(&registry).unwrap().max(libmitsuami_gen::modified());
libmitsuami_gen::write(&files, &include.join("mitsuami"), date)?;
```

It writes `mitsuami_helpers.h` and `mitsuami.hpp` (whose enums hold the
extensions' values too), and for each extension that makes nodes, sends
events or answers requests, `mitsuami_<extension>_helpers.h` and
`mitsuami_<extension>.hpp`:

- a constructor (C) or class (C++) per call that makes a node, the class
  of the kind it makes as its base, and the calls that take that node
  (`made=`) as its methods, a request with a handler or awaited;
- the extension's enums and flags, and its events: a cast each in C
  (`mimiEventAsEditorExitedBTV`), an alias and `on<E>` in C++.

Where clang-format is installed (`CLANG_FORMAT`, or on PATH), the files
come out laid out in Google's style, as people read them; without it, as
generated, which compiles the same. `write` writes only what changed,
dated by what it's made of, so Cargo
doesn't run the build script again and nothing that includes an unchanged
header rebuilds. Without a build script:
`cargo run -p libmitsuami-gen --example generate -- <out> <mimi.xml> [<fragment.xml>...]`.

## Testing the packaging

```sh
tests/build-systems.sh            # and again with --no-extras
tests/build-systems.sh --toolkit gtk   # a variant, with each build system
```

It builds and installs the library with make, CMake and Meson into a
scratch folder. Their Cargo builds share one build folder (in the scratch
folder, unless Cargo's `build.build-dir` names one), so the crates are
built once. Then it builds `hello` all six ways and runs each one:
make and Meson through pkg-config, CMake through `find_package`,
`add_subdirectory` and FetchContent, and Meson as a subproject. It builds
the counters as strict C99 and C11 and as C++20, and runs
the wrappers' tests (`tests/`: each makes a window and checks what the
wrappers did): on Linux, where `gtk4-broadwayd` is installed, GTK's on a
Broadway display, its in-memory one, and Kirigami's on Qt's offscreen one (a
library with both toolkits runs them on each), and on macOS and Windows on the desktop,
where their windows show for a moment. They are `helpers.c` (the C
helpers), `cxx17.cpp` (C++17's chained setters), `requests.cpp` (handlers,
awaiting, cancelling), `callbacks.cpp` (rows, cells and drawing by
lambdas, the node methods), `tweaks.cpp` (the running toolkit's tweak by
a lambda, kept and freed), `embedded.cpp` (a host's loop), `paths.cpp`
(`toApiPath` and `fromApiPath`, no display) and, with extras,
`extras_helpers.c` and `extras.cpp`. Where clang-format and clang-tidy are
installed it also checks the installed wrappers are formatted and that the
examples and tests, and the wrappers they include, pass the analyzer.

On Windows it runs in Git Bash with Visual Studio's environment (a
developer prompt's, or `vcvars64.bat`'s) and Meson and pkgconf on `PATH`
(`pip install meson pkgconf`). Git Bash puts its own `/usr/bin` first, whose
`link` isn't MSVC's linker ("/usr/bin/link: extra operand"), and another
CMake (Strawberry Perl's, say) may come before Visual Studio's: put
`$VCToolsInstallDir/bin/Hostx64/x64` and Visual Studio's CMake and Ninja
first on `PATH` inside bash. Keep `CARGO_HOME` short (the default
`~/.cargo` is): mitsuami's checkout has paths about 190 characters long
below it, and past Windows' 260 Git fails with "path too long", unless
`git config --global core.longpaths true` or Windows' `LongPathsEnabled`
policy lifts the limit. It skips make and builds the counters and
the wrappers' tests with MSVC (its default C, C11 and C17, and C++20). It also
checks the soname, the links, the headers, the registry, the licences, the
extensions the library lists, and that every version matches `Cargo.toml`, the API
version the library reports included.

## Formatting and linting

```sh
pre-commit install                # once per clone
pre-commit run --all-files        # cargo fmt, cargo clippy, clang-format
```

The Rust is held to `rustfmt` and `clippy` (warnings as errors). The
hand-written C and C++ in `examples/` and `tests/` are laid out by
clang-format (`.clang-format`: Google's style) and linted by clang-tidy
(`.clang-tidy`: the static analyzer, every finding an error), which
`tests/build-systems.sh` runs against the installed headers, so the
generated wrappers are analyzed through what includes them.

## License

MIT or Apache-2.0, at your option.

The built library also contains the Rust crates it's made of and Rust's
standard library, whose licences ask that their notices go with it.
`THIRD-PARTY-NOTICES.txt` has them all, and an install puts it in
`share/licenses/mitsuami` with libmitsuami's own licences: a package that
carries the library should carry that folder too. After `Cargo.lock` or the
Rust toolchain changes, `packaging/notices.py` writes it again (it needs
[cargo-about](https://github.com/EmbarkStudios/cargo-about)); the packaging
test fails when it's out of date.
