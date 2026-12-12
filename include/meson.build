# The headers, in <build>/include/mitsuami, so <mitsuami/mitsuami.h>
# resolves in a subproject build as it does once installed. Copied from
# Cargo's build, which writes them next to the library: which there are
# depends on the features, so the folder is the output.
headers = custom_target('mitsuami-headers',
  output: 'mitsuami',
  command: [python, stage, 'files', 'include/mitsuami', '@OUTPUT@',
            '--target-dir', cargo_dir, '--profile', profile],
  depends: lib,
  build_always_stale: true,
  install: true,
  install_dir: get_option('includedir'),
)
