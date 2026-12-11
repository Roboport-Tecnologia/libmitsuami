# libmitsuami fetched and built with the app. To build against a local
# checkout instead: -DFETCHCONTENT_SOURCE_DIR_MITSUAMI=<path>.
cmake_minimum_required(VERSION 3.24)
project(hello LANGUAGES C)

include(FetchContent)
FetchContent_Declare(mitsuami
  GIT_REPOSITORY https://github.com/Roboport-Tecnologia/libmitsuami.git
  GIT_TAG main)
FetchContent_MakeAvailable(mitsuami)

add_executable(hello ../hello/hello.c)
target_link_libraries(hello PRIVATE mitsuami::mitsuami)
mitsuami_copy_runtime(hello)
