# An installed libmitsuami through pkg-config, or else the subproject in
# subprojects/mitsuami (a checkout of this repository).
project('hello', 'c', meson_version: '>= 1.1')

mitsuami = dependency('mitsuami', fallback: ['mitsuami', 'mitsuami_dep'])
executable('hello', '../hello/hello.c', dependencies: mitsuami)
