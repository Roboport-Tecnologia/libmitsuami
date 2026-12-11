# libmitsuami built with the app, from a checkout (here, this repository).
cmake_minimum_required(VERSION 3.21)
project(hello LANGUAGES C)

add_subdirectory(../.. libmitsuami)

add_executable(hello ../hello/hello.c)
target_link_libraries(hello PRIVATE mitsuami::mitsuami)
mitsuami_copy_runtime(hello)
