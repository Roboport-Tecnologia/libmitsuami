# libmitsuami for CMake: through add_subdirectory or FetchContent, or
# installed and found with find_package(mitsuami). Either way apps link
# mitsuami::mitsuami, and C++ apps on mitsuami.hpp mitsuami::mitsuami++. Cargo builds the library; this names it for C.
cmake_minimum_required(VERSION 3.21)

file(READ "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml" _cargo_toml)
string(REGEX MATCH "\nversion = \"([0-9.]+)\"" _ "${_cargo_toml}")
project(mitsuami VERSION "${CMAKE_MATCH_1}" LANGUAGES C)

option(MITSUAMI_EXTRAS "mitsuami-extras widgets (MIMI_ROP_extras): a plug-in, installed beside the library" ON)
option(MITSUAMI_KDE "Qt Quick and Kirigami instead of GTK 4 on Linux (MITSUAMI_TOOLKIT=kde)" OFF)
set(MITSUAMI_TOOLKIT "" CACHE STRING
  "The toolkits the library is built with: empty for the platform's (on Linux gtk-kde), gtk (GTK 4 alone), kde, gtk-kde (GTK 4 and Kirigami, chosen as the app starts), win32, or win32-fallback (WinUI, else Win32)")
set_property(CACHE MITSUAMI_TOOLKIT PROPERTY STRINGS "" gtk kde gtk-kde win32 win32-fallback)
set(MITSUAMI_CARGO_PROFILE "release" CACHE STRING "The Cargo profile to build the library with")

# PATH first, so rustup's cargo honours rust-toolchain.toml; rustup's
# folders after it, for IDEs that start CMake without them on PATH. Only
# the variables that are set: on Windows an unset HOME would make it
# /.cargo/bin, which is C:\.cargo\bin, a folder any user may create.
set(_cargo_paths "")
if(WIN32 AND DEFINED ENV{USERPROFILE})
  list(APPEND _cargo_paths "$ENV{USERPROFILE}/.cargo/bin")
endif()
if(DEFINED ENV{HOME})
  list(APPEND _cargo_paths "$ENV{HOME}/.cargo/bin")
endif()
if(DEFINED ENV{CARGO_HOME})
  list(PREPEND _cargo_paths "$ENV{CARGO_HOME}/bin")
endif()
find_program(CARGO cargo PATHS ${_cargo_paths} REQUIRED)
include(GNUInstallDirs)
# The folders it installs are no one else's to write, whatever the umask:
# the library refuses plug-ins in a folder others can write.
if(NOT DEFINED CMAKE_INSTALL_DEFAULT_DIRECTORY_PERMISSIONS)
  set(CMAKE_INSTALL_DEFAULT_DIRECTORY_PERMISSIONS
    OWNER_READ OWNER_WRITE OWNER_EXECUTE GROUP_READ GROUP_EXECUTE WORLD_READ WORLD_EXECUTE)
endif()

# The C API's major: a breaking release is a new major, and adding functions
# a new minor.
set(MITSUAMI_SOVERSION "${PROJECT_VERSION_MAJOR}")
set(_features "")
# What Cargo builds: the library, and the plug-ins that go beside it, in
# mitsuami/extensions, where it loads them from as an app runs.
# libmitsuami-files puts the headers, registry and wrappers beside it.
set(_packages -p libmitsuami -p libmitsuami-files)
set(_plugins "")
if(MITSUAMI_EXTRAS)
  list(APPEND _features extras)
  list(APPEND _packages -p mitsuami-extras-ffi)
  list(APPEND _plugins mitsuami_extras)
endif()
if(MITSUAMI_KDE)
  if(NOT MITSUAMI_TOOLKIT STREQUAL "" AND NOT MITSUAMI_TOOLKIT STREQUAL "kde")
    message(FATAL_ERROR "MITSUAMI_KDE is MITSUAMI_TOOLKIT=kde, not ${MITSUAMI_TOOLKIT}")
  endif()
  set(MITSUAMI_TOOLKIT kde)
endif()
# Linux's is gtk-kde: GTK 4 linked, and Kirigami loaded as the app starts
# where Qt and Kirigami are installed, so the library needs no Qt to run.
if(MITSUAMI_TOOLKIT STREQUAL "" AND CMAKE_SYSTEM_NAME STREQUAL "Linux")
  set(MITSUAMI_TOOLKIT gtk-kde)
endif()
if(MITSUAMI_TOOLKIT STREQUAL "gtk")
  if(WIN32 OR APPLE)
    message(FATAL_ERROR "MITSUAMI_TOOLKIT=gtk: GTK 4 is Linux's and the BSDs' toolkit")
  endif()
elseif(NOT MITSUAMI_TOOLKIT STREQUAL "")
  if(NOT MITSUAMI_TOOLKIT MATCHES "^(kde|gtk-kde|win32|win32-fallback)$")
    message(FATAL_ERROR "MITSUAMI_TOOLKIT: no toolkit ${MITSUAMI_TOOLKIT} (gtk, kde, gtk-kde, win32, win32-fallback)")
  endif()
  list(APPEND _features "${MITSUAMI_TOOLKIT}")
endif()
list(JOIN _features "," _features)

# Cargo's target folder goes in CARGO_TARGET_DIR, not --target-dir: the
# build script finds it through `cargo metadata`, which can't see the flag.
set(_cargo_dir "${CMAKE_CURRENT_BINARY_DIR}/cargo")
if(MITSUAMI_CARGO_PROFILE STREQUAL "dev")
  set(_built "${_cargo_dir}/debug")
else()
  set(_built "${_cargo_dir}/${MITSUAMI_CARGO_PROFILE}")
endif()
set(_stage "${CMAKE_CURRENT_BINARY_DIR}/stage")
file(MAKE_DIRECTORY "${_stage}/lib/mitsuami/extensions" "${_stage}/include/mitsuami"
  "${_stage}/share/mitsuami/registry")

# The names C build systems expect. Cargo's file is already called mitsuami;
# on Windows it must keep its name, which its import library records.
set(_links "")
if(WIN32)
  set(_lib_name "mitsuami.dll")
  set(_implib_name "mitsuami.lib")
  set(_copy_lib
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${_built}/mitsuami.dll" "${_stage}/lib/${_lib_name}"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${_built}/mitsuami.dll.lib" "${_stage}/lib/${_implib_name}")
  set(_soname "")
elseif(APPLE)
  set(_lib_name "libmitsuami.${MITSUAMI_SOVERSION}.dylib")
  set(_soname "@rpath/${_lib_name}")
  set(_links "libmitsuami.dylib")
  set(_copy_lib
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${_built}/libmitsuami.dylib" "${_stage}/lib/${_lib_name}"
    COMMAND "${CMAKE_COMMAND}" -E create_symlink "${_lib_name}" "${_stage}/lib/libmitsuami.dylib")
else()
  set(_lib_name "libmitsuami.so.${PROJECT_VERSION}")
  set(_soname "libmitsuami.so.${MITSUAMI_SOVERSION}")
  set(_links "${_soname}" "libmitsuami.so")
  set(_copy_lib
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${_built}/libmitsuami.so" "${_stage}/lib/${_lib_name}"
    COMMAND "${CMAKE_COMMAND}" -E create_symlink "${_lib_name}" "${_stage}/lib/${_soname}"
    COMMAND "${CMAKE_COMMAND}" -E create_symlink "${_soname}" "${_stage}/lib/libmitsuami.so")
endif()

# The plug-ins, under Cargo's names: the library finds them by their
# folder, beside it (on Windows the DLL's, bin).
set(_copy_plugins "")
set(_plugin_files "")
foreach(_p IN LISTS _plugins)
  if(WIN32)
    set(_f "${_p}.dll")
  elseif(APPLE)
    set(_f "lib${_p}.dylib")
  else()
    set(_f "lib${_p}.so")
  endif()
  list(APPEND _copy_plugins
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${_built}/${_f}" "${_stage}/lib/mitsuami/extensions/${_f}")
  list(APPEND _plugin_files "${_stage}/lib/mitsuami/extensions/${_f}")
endforeach()

# The headers and the registry, as the build script left them: which there
# are depends on the features.
set(_copy_files
  COMMAND "${CMAKE_COMMAND}" "-DFROM=${_built}/include/mitsuami" "-DTO=${_stage}/include/mitsuami"
          -P "${CMAKE_CURRENT_SOURCE_DIR}/cmake/mitsuamiStage.cmake"
  COMMAND "${CMAKE_COMMAND}" "-DFROM=${_built}/share/mitsuami/registry" "-DTO=${_stage}/share/mitsuami/registry"
          -P "${CMAKE_CURRENT_SOURCE_DIR}/cmake/mitsuamiStage.cmake")

set(_byproducts "")
foreach(_f IN LISTS _links)
  list(APPEND _byproducts "${_stage}/lib/${_f}")
endforeach()
if(WIN32)
  list(APPEND _byproducts "${_stage}/lib/${_implib_name}")
endif()

# Runs Cargo on every build: it knows what changed, and is quick when
# nothing did.
add_custom_target(mitsuami_cargo ALL
  COMMAND "${CMAKE_COMMAND}" -E env "CARGO_TARGET_DIR=${_cargo_dir}"
          "${CARGO}" build --locked --manifest-path "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml" ${_packages}
          --profile "${MITSUAMI_CARGO_PROFILE}" --no-default-features --features "${_features}"
  ${_copy_lib}
  ${_copy_plugins}
  ${_copy_files}
  BYPRODUCTS "${_stage}/lib/${_lib_name}" ${_byproducts} ${_plugin_files}
  WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}"
  USES_TERMINAL
  VERBATIM)

add_library(mitsuami SHARED IMPORTED GLOBAL)
set_target_properties(mitsuami PROPERTIES
  IMPORTED_LOCATION "${_stage}/lib/${_lib_name}"
  INTERFACE_INCLUDE_DIRECTORIES "${_stage}/include")
# For bindings generated from mimi.xml and the extensions' fragments.
set(MITSUAMI_REGISTRY_DIR "${_stage}/share/mitsuami/registry" CACHE INTERNAL "")
if(_soname)
  set_target_properties(mitsuami PROPERTIES IMPORTED_SONAME "${_soname}")
endif()
if(WIN32)
  set_target_properties(mitsuami PROPERTIES IMPORTED_IMPLIB "${_stage}/lib/${_implib_name}")
endif()
add_dependencies(mitsuami mitsuami_cargo)
add_library(mitsuami::mitsuami ALIAS mitsuami)
# Where the plug-ins sit, for mitsuami_copy_runtime.
set_target_properties(mitsuami PROPERTIES MITSUAMI_EXTENSIONS_DIR "${_stage}/lib/mitsuami/extensions")
# mitsuami.hpp, header-only: C++17 over the same library.
add_library(mitsuami_cxx INTERFACE)
target_link_libraries(mitsuami_cxx INTERFACE mitsuami)
target_compile_features(mitsuami_cxx INTERFACE cxx_std_17)
add_library(mitsuami::mitsuami++ ALIAS mitsuami_cxx)
include("${CMAKE_CURRENT_SOURCE_DIR}/cmake/mitsuamiHelpers.cmake")

# Installed: the library with its links, the headers, the registry, a CMake
# package and a pkg-config file. CMake 4.5 can be told the Cargo target makes the
# files; earlier ones don't ask.
set(_made_by "")
if(CMAKE_VERSION VERSION_GREATER_EQUAL 4.5)
  set(_made_by BUILD_DEPENDS mitsuami_cargo)
endif()
if(WIN32)
  install(PROGRAMS "${_stage}/lib/${_lib_name}" DESTINATION "${CMAKE_INSTALL_BINDIR}" ${_made_by})
  install(FILES "${_stage}/lib/${_implib_name}" DESTINATION "${CMAKE_INSTALL_LIBDIR}" ${_made_by})
else()
  set(_lib_files "${_stage}/lib/${_lib_name}")
  foreach(_l IN LISTS _links)
    list(APPEND _lib_files "${_stage}/lib/${_l}")
  endforeach()
  install(PROGRAMS ${_lib_files} DESTINATION "${CMAKE_INSTALL_LIBDIR}" ${_made_by})
endif()
# Beside the library, where it looks: with the DLL on Windows.
if(_plugin_files)
  if(WIN32)
    set(_plugin_dir "${CMAKE_INSTALL_BINDIR}/mitsuami/extensions")
  else()
    set(_plugin_dir "${CMAKE_INSTALL_LIBDIR}/mitsuami/extensions")
  endif()
  install(PROGRAMS ${_plugin_files} DESTINATION "${_plugin_dir}" ${_made_by})
endif()
# mitsuami.hpp is a component of its own (mitsuami++), which a distribution
# may package apart.
install(DIRECTORY "${_stage}/include/mitsuami" DESTINATION "${CMAKE_INSTALL_INCLUDEDIR}" ${_made_by}
  PATTERN mitsuami.hpp EXCLUDE)
install(FILES "${_stage}/include/mitsuami/mitsuami.hpp" DESTINATION "${CMAKE_INSTALL_INCLUDEDIR}/mitsuami"
  COMPONENT mitsuami++ ${_made_by})
install(DIRECTORY "${_stage}/share/mitsuami/registry" DESTINATION "${CMAKE_INSTALL_DATADIR}/mitsuami" ${_made_by})
# What a binary carries: libmitsuami's licences, and those of what's in it.
install(FILES LICENSE-MIT LICENSE-APACHE THIRD-PARTY-NOTICES.txt
  DESTINATION "${CMAKE_INSTALL_DATADIR}/licenses/mitsuami")

include(CMakePackageConfigHelpers)
set(_cmake_dir "${CMAKE_INSTALL_LIBDIR}/cmake/mitsuami")
if(WIN32)
  set(MITSUAMI_INSTALLED_LOCATION "${CMAKE_INSTALL_BINDIR}/${_lib_name}")
  set(MITSUAMI_INSTALLED_IMPLIB "${CMAKE_INSTALL_LIBDIR}/${_implib_name}")
else()
  set(MITSUAMI_INSTALLED_LOCATION "${CMAKE_INSTALL_LIBDIR}/${_lib_name}")
  set(MITSUAMI_INSTALLED_IMPLIB "")
endif()
set(MITSUAMI_INSTALLED_SONAME "${_soname}")
configure_package_config_file(cmake/mitsuamiConfig.cmake.in
  "${CMAKE_CURRENT_BINARY_DIR}/mitsuamiConfig.cmake"
  INSTALL_DESTINATION "${_cmake_dir}")
# Only a new major breaks the API.
write_basic_package_version_file("${CMAKE_CURRENT_BINARY_DIR}/mitsuamiConfigVersion.cmake"
  COMPATIBILITY SameMajorVersion)
install(FILES
  "${CMAKE_CURRENT_BINARY_DIR}/mitsuamiConfig.cmake"
  "${CMAKE_CURRENT_BINARY_DIR}/mitsuamiConfigVersion.cmake"
  cmake/mitsuamiHelpers.cmake
  DESTINATION "${_cmake_dir}")

set(prefix "${CMAKE_INSTALL_PREFIX}")
set(libdir "${CMAKE_INSTALL_FULL_LIBDIR}")
set(includedir "${CMAKE_INSTALL_FULL_INCLUDEDIR}")
set(datadir "${CMAKE_INSTALL_FULL_DATADIR}")
set(version "${PROJECT_VERSION}")
configure_file(mitsuami.pc.in mitsuami.pc @ONLY)
configure_file(mitsuami++.pc.in mitsuami++.pc @ONLY)
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/mitsuami.pc" DESTINATION "${CMAKE_INSTALL_LIBDIR}/pkgconfig")
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/mitsuami++.pc" DESTINATION "${CMAKE_INSTALL_LIBDIR}/pkgconfig"
  COMPONENT mitsuami++)
