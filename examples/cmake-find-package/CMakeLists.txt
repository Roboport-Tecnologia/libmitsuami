# An installed libmitsuami (CMAKE_PREFIX_PATH=<its prefix> if it isn't a
# system one): hello in C, and the counter in C++ on mitsuami.hpp.
cmake_minimum_required(VERSION 3.21)
project(hello LANGUAGES C CXX)

find_package(mitsuami 1.0 REQUIRED COMPONENTS mitsuami++)

add_executable(hello ../hello/hello.c)
target_link_libraries(hello PRIVATE mitsuami::mitsuami)
mitsuami_copy_runtime(hello)

add_executable(counter ../counter/counter.cpp)
target_link_libraries(counter PRIVATE mitsuami::mitsuami++)
target_compile_features(counter PRIVATE cxx_std_20)
mitsuami_copy_runtime(counter)
