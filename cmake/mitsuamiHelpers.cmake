# mitsuami_copy_runtime(<target>): copies libmitsuami next to <target>
# after it's built, so it runs from its build folder. Windows needs it, as
# a DLL is found next to the program, not through an rpath; elsewhere it
# does nothing.
function(mitsuami_copy_runtime target)
  if(WIN32)
    add_custom_command(TARGET "${target}" POST_BUILD
      COMMAND "${CMAKE_COMMAND}" -E copy_if_different
              "$<TARGET_FILE:mitsuami::mitsuami>" "$<TARGET_FILE_DIR:${target}>"
      VERBATIM)
  endif()
endfunction()
