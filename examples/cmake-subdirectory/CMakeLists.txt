# libmitsuami built with the app, from a checkout (here, this repository):
# hello in C, and the counter in C++ on mitsuami.hpp.
cmake_minimum_required(VERSION 3.21)
project(hello LANGUAGES C CXX)

add_subdirectory(../.. libmitsuami)

add_executable(hello ../hello/hello.c)
target_link_libraries(hello PRIVATE mitsuami::mitsuami)
mitsuami_copy_runtime(hello)

add_executable(counter ../counter/counter.cpp)
target_link_libraries(counter PRIVATE mitsuami::mitsuami++)
target_compile_features(counter PRIVATE cxx_std_20)
mitsuami_copy_runtime(counter)
