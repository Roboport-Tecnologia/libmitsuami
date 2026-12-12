# libmitsuami

Packaging only. The C ABI lives in mitsuami (`crates/mitsuami-ffi`) and
mitsuami-extras (`crates/mitsuami-extras-ffi`). Add or change functions
there and regenerate their headers. Nothing here defines ABI code.

## Layout

- `Cargo.toml`, `src/lib.rs`: a `cdylib` named `mitsuami` that links the
  FFI crates in. One library holds both, because two copies of mitsuami in
  one process would be two cores. `cargo tree -i mitsuami` must show one.
- `build.rs`: sets the soname (`libmitsuami.so.<major>`), the macOS install
  name (`@rpath/libmitsuami.<major>.dylib`) and compatibility version, and
  copies the headers from `DEP_MITSUAMI_INCLUDE` and
  `DEP_MITSUAMI_EXTRAS_INCLUDE` into `target[/<triple>]/<profile>/include/mitsuami/`.
- `CMakeLists.txt` and `cmake/`, `meson.build` with `meson_options.txt` and
  `include/mitsuami/meson.build`, `Makefile`, `mitsuami.pc.in`: the three
  packagings. Each runs Cargo, then renames the library and adds the links.
  Meson does this through `packaging/stage.py`.
- `examples/`: one hello program, and a folder per way of building it.
- `tests/build-systems.sh`: the packaging test.

## Rules

- Pass Cargo's target folder as `CARGO_TARGET_DIR`, never `--target-dir`.
  `build.rs` finds the folder with `cargo metadata`, which can't see the
  flag. `OUT_DIR` doesn't work for this, because `build.build-dir` (set on
  the maintainer's machine) moves it out of the target folder.
- `build.rs` writes a header only when its content changed, and gives the
  copy the source's mtime. Otherwise Cargo, which dates a run from its
  start, would rerun the script and relink on every build.
- The version is `Cargo.toml`'s. CMake and the Makefile read it from there.
  `meson.build` repeats it and the test checks they match. The soname is
  its major, everywhere derived, never written: all of 0.x is `.so.0`,
  and from 1.0 on, breaking the ABI means a new major. Adding functions
  is a new minor. A new major (and any 0.x minor) also needs the version
  `find_package` asks for in `examples/cmake-find-package` and the README:
  the CMake package refuses other majors (other 0.x minors).
- Dependencies are exact: this library ships as a binary. The FFI crates
  come from git branches (mitsuami `c-api`, mitsuami-extras `c-header`),
  pinned by `Cargo.lock`, until they're released, then tags. After pushing
  to either branch, `cargo update -p mitsuami-ffi -p mitsuami-extras-ffi`
  moves the lock. `c-header` takes mitsuami-ffi from `c-api` too: Cargo
  can't patch a git URL to another ref of the same URL, so the two must
  agree at the source. `[patch.crates-io]` holds extras' `mitsuami` on
  `c-api`'s; `cargo tree -i mitsuami --features extras` must show one.
- After touching the packaging, run `tests/build-systems.sh` and
  `tests/build-systems.sh --extras`.
- Commits: imperative, plain subjects. Tags are signed.
