#!/usr/bin/env python3
"""Builds libmitsuami with Cargo and stages it as C build systems expect it.

    stage.py lib OUT [--features F] [--plugins P] [--profile P] [--target-dir D]
        (F is every feature: Cargo's defaults are left off; P is the
        plug-ins Cargo builds with the library, each <package>=<library>,
        which are put in mitsuami/extensions beside it too)
        The library, named for its API (the major version): on Linux and
        the BSDs libmitsuami.so.<version> with the libmitsuami.so.<major>
        and libmitsuami.so links, on macOS libmitsuami.<major>.dylib with
        a libmitsuami.dylib link, and on Windows mitsuami.dll with its
        import library mitsuami.lib.
    stage.py plugin FILE OUT [--profile P] [--target-dir D]
        A plug-in the library's build made, under Cargo's name: it's
        installed in mitsuami/extensions beside the library.
    stage.py files FOLDER OUT [--profile P] [--target-dir D]
        The files the build script put in FOLDER of the profile's folder
        (include/mitsuami, share/mitsuami/registry), and nothing else: which
        there are depends on the features.

Meson runs it; the Makefile and CMake do the same steps themselves.
Cargo's target folder is passed as CARGO_TARGET_DIR, not --target-dir:
the build script finds it through `cargo metadata`, which reads the
variable but can't see the flag.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
def version():
    text = (ROOT / "Cargo.toml").read_text()
    return re.search(r'^version = "([^"]+)"', text, re.M).group(1)


def soversion():
    # The C API's major: a breaking release is a new major.
    return version().split(".")[0]


def profile_dir(args):
    # Cargo calls the dev profile's folder debug.
    return Path(args.target_dir) / ("debug" if args.profile == "dev" else args.profile)


def copy(src, dst):
    if not dst.exists() or dst.read_bytes() != src.read_bytes():
        shutil.copy2(src, dst)


def link(name, target, out):
    path = out / name
    if path.is_symlink() and os.readlink(path) == target:
        return
    if path.exists() or path.is_symlink():
        path.unlink()
    path.symlink_to(target)


def lib(args):
    env = dict(os.environ, CARGO_TARGET_DIR=str(Path(args.target_dir).resolve()))
    cmd = [os.environ.get("CARGO", "cargo"), "build", "--locked", "--manifest-path", str(ROOT / "Cargo.toml"),
           "-p", "libmitsuami", "-p", "libmitsuami-files", "--profile", args.profile, "--no-default-features"]
    plugins = [p.split("=") for p in filter(None, args.plugins.split(","))]
    for package, _ in plugins:
        cmd += ["-p", package]
    if args.features:
        cmd += ["--features", args.features]
    # From the checkout, as CMake and make run it: rustup picks the toolchain
    # by the folder Cargo runs in, so rust-toolchain.toml is honoured. Run
    # from Meson's build folder it used the default toolchain, a second build
    # of every crate, and relinked the library the other builds share.
    subprocess.run(cmd, env=env, check=True, cwd=ROOT)

    built = profile_dir(args)
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    if sys.platform == "darwin":
        real = f"libmitsuami.{soversion()}.dylib"
        copy(built / "libmitsuami.dylib", out / real)
        link("libmitsuami.dylib", real, out)
    elif sys.platform == "win32":
        copy(built / "mitsuami.dll", out / "mitsuami.dll")
        copy(built / "mitsuami.dll.lib", out / "mitsuami.lib")
    else:
        real = f"libmitsuami.so.{version()}"
        copy(built / "libmitsuami.so", out / real)
        link(f"libmitsuami.so.{soversion()}", real, out)
        link("libmitsuami.so", f"libmitsuami.so.{soversion()}", out)
    # Beside the built library too, where it looks: for what runs against
    # it before it's installed (a subproject's programs, the tests).
    beside = out / "mitsuami" / "extensions"
    shutil.rmtree(beside, ignore_errors=True)
    beside.mkdir(parents=True)
    for _, name in plugins:
        file = plugin_file(name)
        copy(built / file, beside / file)


def plugin_file(name):
    if sys.platform == "darwin":
        return f"lib{name}.dylib"
    if sys.platform == "win32":
        return f"{name}.dll"
    return f"lib{name}.so"


def plugin(args):
    src = profile_dir(args) / args.file
    if not src.is_file():
        sys.exit(f"{src} is missing: build the library first")
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    copy(src, out)


def files(args):
    src = profile_dir(args) / args.folder
    if not src.is_dir():
        sys.exit(f"{src} is missing: build the library first")
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    names = {f.name for f in src.iterdir()}
    for f in out.iterdir():
        if f.name not in names:
            f.unlink()
    for name in sorted(names):
        copy(src / name, out / name)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("what", choices=["lib", "plugin", "files", "version"])
    parser.add_argument("args", nargs="*")
    parser.add_argument("--features", default="")
    parser.add_argument("--plugins", default="")
    parser.add_argument("--profile", default="release")
    parser.add_argument("--target-dir", default=str(ROOT / "target"))
    args = parser.parse_args()
    if args.what == "version":
        print(version())
    elif args.what == "lib":
        (args.out,) = args.args
        lib(args)
    elif args.what == "plugin":
        args.file, args.out = args.args
        plugin(args)
    else:
        args.folder, args.out = args.args
        files(args)


main()
