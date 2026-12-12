# An installed libmitsuami through pkg-config, or else the subproject in
# subprojects/mitsuami (a checkout of this repository): hello in C, and the
# counter in C++ on mitsuami.hpp.
project('hello', 'c', 'cpp', meson_version: '>= 1.1')

mitsuami = dependency('mitsuami', fallback: ['mitsuami', 'mitsuami_dep'])
executable('hello', '../hello/hello.c', dependencies: mitsuami)

mitsuami_cxx = dependency('mitsuami++', fallback: ['mitsuami', 'mitsuami_cxx_dep'])
executable('counter', '../counter/counter.cpp', dependencies: mitsuami_cxx, override_options: ['cpp_std=c++20'])
