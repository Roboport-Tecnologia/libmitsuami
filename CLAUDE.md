# libmitsuami

Packaging, and the wrappers over the C API. The C API (`mimi*`, design in
mitsuami's `crates/mitsuami-ffi/DESIGN.md`) lives in mitsuami
(`crates/mitsuami-ffi`, `crates/mitsuami-ffi-platform`); mitsuami-extras'
(`crates/mitsuami-extras-ffi`) is a plug-in, a library of its own that
this one loads as an app runs (`DESIGN.md` §10). Add or change functions
there and regenerate their headers and registry. Nothing here defines ABI
code.

## Layout

- `Cargo.toml`, `src/lib.rs`: a `cdylib` named `mitsuami` that links the
  FFI crates in and lists the extensions (`mitsuami_ffi::extensions!`):
  the core and the platform's. One library holds them, because two
  copies of mitsuami in one process would be two cores. `cargo tree -i
  mitsuami` must show one. The `extras` feature links nothing: it makes
  mitsuami-extras-ffi a dependency, so the packagings can build its
  plug-in beside the library (`cargo build -p libmitsuami -p
  mitsuami-extras-ffi`) and install it in `mitsuami/extensions`, where
  the library loads plug-ins from. A plug-in has no mitsuami in it.
- `build.rs`: sets the soname (`libmitsuami.so.<major>`), the macOS install
  name (`@rpath/libmitsuami.<major>.dylib`) and compatibility version, and
  nothing else: a build script that runs again rebuilds and relinks its
  crate.
- `files/`: `libmitsuami-files`, an empty crate that nothing links, whose
  `build.rs` copies each FFI crate's headers (`DEP_*_INCLUDE`) into
  `target[/<triple>]/<profile>/include/mitsuami/` and registry
  (`DEP_*_REGISTRY`) into `.../share/mitsuami/registry/`, and generates the
  wrappers there. It runs again for each target folder (`build.build-dir`
  shares one build folder between them), so it's kept out of the library's
  package. The packagings build it beside the library
  (`-p libmitsuami -p libmitsuami-files`), and a plain `cargo build` does
  (`default-members`). They copy those folders whole: which files there are
  depends on the features. Extras' header and fragment come from its
  crate's folder, found with `cargo metadata`: Cargo passes `DEP_*` only
  of crates that are linked.
- `gen/`: `libmitsuami-gen`, the wrappers' generator, a workspace member
  that `files/build.rs` calls and any library with extensions of its own can
  (mitsuami-ffi's `DESIGN.md` §12b). `src/registry.rs` reads `mimi.xml`
  and the fragments, `src/helpers.rs` writes `mitsuami_helpers.h` and a
  `mitsuami_<extension>_helpers.h` per extension, `src/hpp.rs`
  `mitsuami.hpp` (the CMake component and pkg-config module `mitsuami++`)
  and a `mitsuami_<extension>.hpp`, and `src/lib.rs` lays them out with
  clang-format and writes them. Extensions' calls go through
  `mimiGetInstanceProcAddr`. The core's header never names an extension:
  an extension's classes are made with `add<T>`, not a named adder.
  What a wrapper may do comes from registry facts, never from names:
  `kinds=` (which classes get a call or a setter), `made=` (an extension's
  methods and handlers), `kind=` (an output's class), `answer=` (requests),
  `bitvalues=` (masks), `path=` (`std::filesystem::path`), a
  funcpointer's parameters (a call that sets a node's callback, a
  `PFN_` beside its `userData`, is a `T` for `node.set<T>(f)`), and a
  command's return type (only `MimiResult` calls are checked and thrown). They read the registry as any binding would;
  a fact it lacks is added in mitsuami-ffi-gen, not guessed here. It's a
  library: its dependencies are caret versions, unlike libmitsuami's.
- `CMakeLists.txt` and `cmake/`, `meson.build` with `meson_options.txt` and
  `include/meson.build`, `Makefile`, `mitsuami.pc.in`: the three
  packagings. Each runs Cargo, then renames the library and adds the links,
  and puts the plug-ins it built in `lib/mitsuami/extensions` (staged
  beside the built library too, so what runs before an install finds
  them). Meson does this through `packaging/stage.py`.
- `THIRD-PARTY-NOTICES.txt`: the licences of the crates and Rust's standard
  library, which a binary has to carry; the packagings install it with
  libmitsuami's own in `share/licenses/mitsuami`. `packaging/notices.py`
  generates it with cargo-about (`about.toml` has the licences accepted):
  run it when a lock move or a new toolchain changes what's linked. The
  test's check says when (`--check`, where cargo-about is installed).
- `packaging/release-linux.sh`: the Linux library as a release has it, built
  from HEAD in a Debian 13 container (`packaging/release-linux/`, podman): the
  shim doesn't load on a Qt older than its own, so it's built against the
  oldest. It leaves a `.tar.xz` for the bindings' packages. Its target folder
  is new each time: with vendored crates, one kept from before a lock move
  gives a library of old and new crates, with no error.
- `examples/`: one hello program, and a folder per way of building it;
  `examples/counter/`, the counter written each way (on the API, with the
  helpers, in C++).
- `tests/*.c`, `tests/*.cpp`: the wrappers' tests, which
  `tests/build-systems.sh` builds against the installed headers and runs.
- `tests/build-systems.sh`: the packaging test. It also builds the
  counters and runs the wrappers' tests: on Linux on a private Broadway
  display (`gtk4-broadwayd`) for GTK and Qt's offscreen one for Kirigami
  (each, with both toolkits), so nothing opens on the desktop; on macOS on
  the desktop, where their windows show for a moment. On Windows it needs
  Git Bash with Visual Studio's environment (`vcvars64.bat`'s) and Meson
  and pkgconf on `PATH`; it builds with MSVC, skips make, and runs the
  wrappers' tests on the desktop too.

## Rules

- Pass Cargo's target folder as `CARGO_TARGET_DIR`, never `--target-dir`.
  `files/build.rs` finds the folder with `cargo metadata`, which can't see the
  flag. `OUT_DIR` doesn't work for this, because `build.build-dir` (set on
  the maintainer's machine) moves it out of the target folder.
- `files/build.rs` writes a file only when its content changed, and gives the
  copy the source's mtime (and the folder its newest file's, when a file
  came or went). Otherwise Cargo, which dates a run from its start, would
  rerun the script on every build, and everything that includes a header
  would rebuild.
- The version is `Cargo.toml`'s, and it is the C API's: its major and
  minor are `MIMI_CURRENT_API_VERSION`'s (the test checks what the
  library reports). CMake and the Makefile read it from there.
  `meson.build` repeats it and the test checks they match. The soname is
  its major, everywhere derived, never written. Breaking the API means a
  new major; adding functions is a new minor. A new major also needs the
  version `find_package` asks for in `examples/cmake-find-package` and
  the README: the CMake package refuses other majors.
- Dependencies are exact: this library ships as a binary. The FFI crates
  come from git branches (mitsuami `c-api`, mitsuami-extras `c-header`),
  pinned by `Cargo.lock`, until they're released, then tags. After pushing
  to either branch, `cargo update -p mitsuami-ffi -p mitsuami-extras-ffi`
  moves the lock (mitsuami-ffi-platform moves with mitsuami-ffi).
  Extras is a plug-in on mitsuami-sys alone, so it brings no mitsuami of
  its own into the graph: `cargo tree -i mitsuami` must show one.
- Formatting and linting: `rustfmt` and `clippy -D warnings` for the Rust,
  clang-format (Google's style, `.clang-format`) for the hand-written C and
  C++ in `examples/` and `tests/`, all three as pre-commit hooks
  (`.pre-commit-config.yaml`; `pre-commit run --all-files`). clang-tidy
  (`.clang-tidy`: the static analyzer, every finding an error) needs the
  generated headers, so `tests/build-systems.sh` runs it. libmitsuami-gen
  runs clang-format (Google's style, given on the command line) on what it
  generates, where it's installed, and the test checks the installed
  wrappers are formatted and pass the analyzer through what includes them.
- After touching the packaging, run `tests/build-systems.sh` and
  `tests/build-systems.sh --no-extras`, and on Linux also
  `tests/build-systems.sh --toolkit gtk` and
  `tests/build-systems.sh --toolkit kde`.
- Other sessions work beside this one: mitsuami's c-api branch has its
  own, and the C showcase and SourceGit ports send their gaps here. A gap
  in the C API or registry goes to the c-api session with the case and a
  proposal; once it's pushed, move the lock, test, push, and tell whoever
  asked.
- Commits: imperative, plain subjects. Tags are signed.
