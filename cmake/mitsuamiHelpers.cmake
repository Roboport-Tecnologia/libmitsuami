# mitsuami_copy_runtime(<target>): copies libmitsuami next to <target>
# after it's built, with the plug-ins it loads from mitsuami/extensions
# beside it, so it runs from its build folder. Windows needs it, as a DLL
# is found next to the program, not through an rpath; elsewhere it does
# nothing.
function(mitsuami_copy_runtime target)
  if(WIN32)
    set(_copy_extensions "")
    get_target_property(_extensions mitsuami::mitsuami MITSUAMI_EXTENSIONS_DIR)
    if(_extensions)
      set(_copy_extensions
        COMMAND "${CMAKE_COMMAND}" -E copy_directory
                "${_extensions}" "$<TARGET_FILE_DIR:${target}>/mitsuami/extensions")
    endif()
    add_custom_command(TARGET "${target}" POST_BUILD
      COMMAND "${CMAKE_COMMAND}" -E copy_if_different
              "$<TARGET_FILE:mitsuami::mitsuami>" "$<TARGET_FILE_DIR:${target}>"
      ${_copy_extensions}
      VERBATIM)
  endif()
endfunction()
