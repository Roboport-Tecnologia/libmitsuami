# Copied from Cargo's build, which writes them next to the library.
header_outputs = ['mitsuami.h']
header_args = []
if get_option('extras')
  header_outputs += 'mitsuami_extras.h'
  header_args += '--extras'
endif

headers = custom_target('mitsuami-headers',
  output: header_outputs,
  command: [python, stage, 'headers', '@OUTDIR@', '--target-dir', cargo_dir,
            '--profile', profile, header_args],
  depends: lib,
  build_always_stale: true,
  install: true,
  install_dir: get_option('includedir') / 'mitsuami',
)
