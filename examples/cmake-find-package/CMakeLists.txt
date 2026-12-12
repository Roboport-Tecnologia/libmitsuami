# An installed libmitsuami (CMAKE_PREFIX_PATH=<its prefix> if it isn't a
# system one).
cmake_minimum_required(VERSION 3.21)
project(hello LANGUAGES C)

find_package(mitsuami 1.0 REQUIRED)

add_executable(hello ../hello/hello.c)
target_link_libraries(hello PRIVATE mitsuami::mitsuami)
mitsuami_copy_runtime(hello)
