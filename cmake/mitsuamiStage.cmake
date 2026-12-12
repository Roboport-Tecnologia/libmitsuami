# cmake -DFROM=<folder> -DTO=<folder> -P mitsuamiStage.cmake: makes TO hold
# FROM's files and nothing else. A file that's already there and dated the
# same isn't copied again, so what includes it isn't rebuilt.
# A script starts on CMake's oldest policies, which lack IN_LIST.
cmake_minimum_required(VERSION 3.21)
file(GLOB _from RELATIVE "${FROM}" "${FROM}/*")
file(GLOB _to RELATIVE "${TO}" "${TO}/*")
foreach(_f IN LISTS _to)
  if(NOT _f IN_LIST _from)
    file(REMOVE "${TO}/${_f}")
  endif()
endforeach()
file(COPY "${FROM}/" DESTINATION "${TO}")
