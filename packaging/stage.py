#!/usr/bin/env python3
"""Builds libmitsuami with Cargo and stages it as C build systems expect it.

    stage.py lib OUT [--features F] [--profile P] [--target-dir D]
        The library, named for its ABI (the major version): on Linux and
        the BSDs libmitsuami.so.<version> with the libmitsuami.so.<major>
        and libmitsuami.so links, on macOS libmitsuami.<major>.dylib with
        a libmitsuami.dylib link, and on Windows mitsuami.dll with its
        import library mitsuami.lib.
    stage.py headers OUT [--extras] [--profile P] [--target-dir D]
        mitsuami.h, and mitsuami_extras.h with --extras.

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
    # The ABI's version: every 0.x is 0, and from 1.0 on a breaking release
    # is a new major.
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
    cmd = [os.environ.get("CARGO", "cargo"), "build", "--manifest-path", str(ROOT / "Cargo.toml"),
           "--profile", args.profile]
    if args.features:
        cmd += ["--features", args.features]
    subprocess.run(cmd, env=env, check=True)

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


def headers(args):
    src = profile_dir(args) / "include" / "mitsuami"
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    names = ["mitsuami.h"] + (["mitsuami_extras.h"] if args.extras else [])
    for name in names:
        if not (src / name).exists():
            sys.exit(f"{src / name} is missing: build the library first")
        copy(src / name, out / name)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("what", choices=["lib", "headers", "version"])
    parser.add_argument("out", nargs="?")
    parser.add_argument("--features", default="")
    parser.add_argument("--extras", action="store_true")
    parser.add_argument("--profile", default="release")
    parser.add_argument("--target-dir", default=str(ROOT / "target"))
    args = parser.parse_args()
    if args.what == "version":
        print(version())
    else:
        {"lib": lib, "headers": headers}[args.what](args)


main()
