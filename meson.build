# libmitsuami for Meson: as a subproject (dependency('mitsuami') finds it
# through override_dependency) or installed, with a pkg-config file.
# Cargo builds the library; packaging/stage.py names it for C.
project('mitsuami', 'c',
  version: '1.0.0', # Cargo.toml's; tests/build-systems.sh checks they match
  meson_version: '>= 1.1',
  license: 'MIT OR Apache-2.0',
)

python = import('python').find_installation()
stage = files('packaging/stage.py')
cargo_dir = meson.current_build_dir() / 'cargo'
profile = get_option('cargo_profile')

features = []
# The plug-ins built with the library and installed beside it, in
# mitsuami/extensions, where it loads them from as an app runs: Cargo's
# package and the library it makes.
plugins = []
if get_option('extras')
  features += 'extras'
  plugins += [['mitsuami-extras-ffi', 'mitsuami_extras']]
endif
toolkit = get_option('toolkit')
if get_option('kde')
  if toolkit not in ['default', 'kde']
    error('kde is toolkit=kde, not ' + toolkit)
  endif
  toolkit = 'kde'
endif
# Linux's is gtk-kde: GTK 4 linked, and Kirigami loaded as the app starts
# where Qt and Kirigami are installed, so the library needs no Qt to run.
if toolkit == 'default' and host_machine.system() == 'linux'
  toolkit = 'gtk-kde'
endif
if toolkit == 'gtk'
  if host_machine.system() in ['windows', 'darwin']
    error('toolkit=gtk: GTK 4 is Linux\'s and the BSDs\' toolkit')
  endif
elif toolkit != 'default'
  features += toolkit
endif

version = meson.project_version()
# The C API's major: a breaking release is a new major, and adding functions
# a new minor.
soversion = version.split('.')[0]
if host_machine.system() == 'windows'
  # The DLL keeps Cargo's name, which its import library records. Programs
  # find it next to them or on PATH, so it's installed in bin.
  lib_outputs = ['mitsuami.dll', 'mitsuami.lib']
  lib_install = [get_option('bindir'), get_option('libdir')]
  link_index = 1
elif host_machine.system() == 'darwin'
  lib_outputs = ['libmitsuami.' + soversion + '.dylib', 'libmitsuami.dylib']
  # Meson would install the link as a copy, so it's made below.
  lib_install = [get_option('libdir'), false]
  link_index = 0
  install_symlink('libmitsuami.dylib',
    pointing_to: 'libmitsuami.' + soversion + '.dylib', install_dir: get_option('libdir'))
else
  lib_outputs = ['libmitsuami.so.' + version, 'libmitsuami.so.' + soversion, 'libmitsuami.so']
  # Meson would install the links as copies, so they're made below.
  lib_install = [get_option('libdir'), false, false]
  link_index = 2
  install_symlink('libmitsuami.so.' + soversion,
    pointing_to: 'libmitsuami.so.' + version, install_dir: get_option('libdir'))
  install_symlink('libmitsuami.so',
    pointing_to: 'libmitsuami.so.' + soversion, install_dir: get_option('libdir'))
endif

plugin_packages = []
foreach plugin : plugins
  plugin_packages += plugin[0] + '=' + plugin[1]
endforeach

lib = custom_target('libmitsuami',
  output: lib_outputs,
  command: [python, stage, 'lib', '@OUTDIR@', '--target-dir', cargo_dir,
            '--profile', profile, '--features', ','.join(features),
            '--plugins', ','.join(plugin_packages)],
  # Cargo knows what changed; it's quick when nothing did.
  build_always_stale: true,
  console: true,
  install: true,
  install_dir: lib_install,
)

# On Windows, Meson's default prefix is a drive's root (C:\), where any user
# may write the folders it makes: the DLL and the plug-ins the library loads
# from beside it would be theirs to replace.
_prefix = get_option('prefix').strip('/\\')
if host_machine.system() == 'windows' and _prefix.endswith(':')
  warning('installing to ' + get_option('prefix') + ', where any user may replace the DLL and its plug-ins: pass --prefix "C:\\Program Files\\mitsuami"')
endif

# Each plug-in, under Cargo's name: the library finds them by their folder,
# beside it (on Windows the DLL's, bin).
plugin_dir = (host_machine.system() == 'windows' ? get_option('bindir') : get_option('libdir')) / 'mitsuami' / 'extensions'
foreach plugin : plugins
  if host_machine.system() == 'windows'
    plugin_file = plugin[1] + '.dll'
  elif host_machine.system() == 'darwin'
    plugin_file = 'lib' + plugin[1] + '.dylib'
  else
    plugin_file = 'lib' + plugin[1] + '.so'
  endif
  custom_target(plugin[1],
    output: plugin_file,
    command: [python, stage, 'plugin', plugin_file, '@OUTPUT@',
              '--target-dir', cargo_dir, '--profile', profile],
    depends: lib,
    build_always_stale: true,
    install: true,
    install_dir: plugin_dir,
  )
endforeach

subdir('include')

# mimi.xml and the extensions' fragments, for bindings generated from them.
registry = custom_target('mitsuami-registry',
  output: 'registry',
  command: [python, stage, 'files', 'share/mitsuami/registry', '@OUTPUT@',
            '--target-dir', cargo_dir, '--profile', profile],
  depends: lib,
  build_always_stale: true,
  install: true,
  install_dir: get_option('datadir') / 'mitsuami',
)

# What a binary carries: libmitsuami's licences, and those of what's in it.
install_data('LICENSE-MIT', 'LICENSE-APACHE', 'THIRD-PARTY-NOTICES.txt',
  install_dir: get_option('datadir') / 'licenses' / 'mitsuami')

mitsuami_dep = declare_dependency(
  link_with: lib[link_index],
  include_directories: include_directories('include'),
  sources: headers,
  variables: {'registrydir': registry.full_path()},
)
meson.override_dependency('mitsuami', mitsuami_dep)
# mitsuami.hpp: C++17 over the same library, header-only.
mitsuami_cxx_dep = declare_dependency(dependencies: mitsuami_dep)
meson.override_dependency('mitsuami++', mitsuami_cxx_dep)

pc = configuration_data()
pc.set('prefix', get_option('prefix'))
pc.set('libdir', get_option('prefix') / get_option('libdir'))
pc.set('includedir', get_option('prefix') / get_option('includedir'))
pc.set('datadir', get_option('prefix') / get_option('datadir'))
pc.set('version', version)
foreach name : ['mitsuami', 'mitsuami++']
  configure_file(
    input: name + '.pc.in',
    output: name + '.pc',
    configuration: pc,
    install_dir: get_option('libdir') / 'pkgconfig',
  )
endforeach
