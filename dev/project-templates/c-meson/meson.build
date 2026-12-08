project(
  '{{name}}',
  'c',
  version: '{{version}}',
  license: 'MIT',
  default_options: [
    'warning_level=3',
    'werror=true',
    'b_lto=true',
    'b_pie=true',
    'c_std=c11',
    'buildtype=debugoptimized'
  ],
  meson_version: '>= 1.0.0'
)

# ============================================================================
# Dependencies
# ============================================================================

# Required dependencies
glib_dep = dependency('glib-2.0', version: '>=2.70', required: true)
# Add more dependencies as needed:
# json_dep = dependency('json-glib-1.0', required: true)
# sqlite_dep = dependency('sqlite3', required: true)

# Thread support
thread_dep = dependency('threads', required: true)

# Math library
m_dep = cc.find_library('m', required: false)

# ============================================================================
# Compiler flags
# ============================================================================

# Base warnings
base_c_args = [
  '-Wall',
  '-Wextra',
  '-Wpedantic',
  '-Werror',
  '-Wshadow',
  '-Wcast-align',
  '-Wcast-qual',
  '-Wconversion',
  '-Wdouble-promotion',
  '-Wfloat-equal',
  '-Wformat=2',
  '-Wnull-dereference',
  '-Wstrict-prototypes',
  '-Wswitch-default',
  '-Wswitch-enum',
  '-Wundef',
  '-Wunused',
  '-fstack-protector-strong',
  '-fstack-clash-protection',
  '-fcf-protection=full',
  '-D_FORTIFY_SOURCE=2',
  '-D_GNU_SOURCE',
  '-D_POSIX_C_SOURCE=200809L'
]

# Debug-specific flags
debug_c_args = [
  '-g3',
  '-Og',
  '-fno-omit-frame-pointer',
  '-DDEBUG'
]

# Release-specific flags
release_c_args = [
  '-O3',
  '-DNDEBUG',
  '-fomit-frame-pointer'
]

# Apply flags based on build type
build_type = get_option('buildtype')
if build_type == 'debug'
  add_project_arguments(debug_c_args, language: 'c')
elif build_type == 'release'
  add_project_arguments(release_c_args, language: 'c')
endif

add_project_arguments(base_c_args, language: 'c')

# ============================================================================
# Library
# ============================================================================

# Library sources
lib_sources = files(
  'src/{{name}}.c',
  # Add more source files here
)

# Public headers
lib_headers = [
  'include/{{name}}.h',
  # Add more headers here
]

# Install headers
install_headers(lib_headers, subdir: '{{name}}')

# Create shared library
lib = shared_library(
  '{{name}}',
  lib_sources,
  dependencies: [glib_dep, thread_dep, m_dep],
  include_directories: include_directories('include'),
  install: true,
  version: meson.project_version(),
  soversion: meson.project_version().split('.')[0],
  darwin_versions: [meson.project_version(), meson.project_version().split('.')[0]],
  gnu_symbol_visibility: 'hidden'
)

# Create static library
lib_static = static_library(
  '{{name}}',
  lib_sources,
  dependencies: [glib_dep, thread_dep, m_dep],
  include_directories: include_directories('include'),
  install: true
)

# ============================================================================
# Executable
# ============================================================================

exe = executable(
  '{{name}}',
  'src/main.c',
  dependencies: [lib, glib_dep, thread_dep, m_dep],
  include_directories: include_directories('include'),
  install: true
)

# ============================================================================
# Tests
# ============================================================================

test_sources = files(
  'tests/test_main.c',
  'tests/test_{{name}}.c'
)

test_exe = executable(
  'test-{{name}}',
  test_sources,
  dependencies: [lib, glib_dep, thread_dep, m_dep],
  include_directories: include_directories('include'),
  install: false
)

test('unit-tests', test_exe)

# ============================================================================
# Benchmarks (optional)
# ============================================================================

# bench_sources = files('benches/bench_{{name}}.c')
# bench_exe = executable('bench-{{name}}', bench_sources, dependencies: [lib, glib_dep, thread_dep, m_dep], include_directories: include_directories('include'), install: false)
# run_benchmark = run_command(bench_exe.full_path())
# benchmark('bench-{{name}}', run_benchmark)

# ============================================================================
# pkg-config
# ============================================================================

pkg = import('pkgconfig')
pkg.generate(
  name: '{{name}}',
  description: '{{description}}',
  version: meson.project_version(),
  libs: [lib],
  requires: ['glib-2.0'],
  cflags: ['-I${includedir}/{{name}}']
)

# ============================================================================
# Documentation (optional)
# ============================================================================

# doxygen = find_program('doxygen', required: false)
# if doxygen.found()
#   doxygen_config = configure_file(
#     input: 'docs/Doxyfile.in',
#     output: 'Doxyfile',
#     configuration: {
#       'PROJECT_NAME': meson.project_name(),
#       'PROJECT_VERSION': meson.project_version(),
#       'INPUT': 'include src',
#       'OUTPUT_DIRECTORY': 'docs/html'
#     }
#   )
#   custom_target(
#     'doxygen',
#     input: doxygen_config,
#     output: 'html/index.html',
#     command: [doxygen, '@INPUT@'],
#     build_by_default: false
#   )
# endif

# ============================================================================
# Installation
# ============================================================================

# Install pkg-config file
install_data(
  pkg.generate().install_dir.join('{{name}}.pc'),
  install_dir: get_option('libdir') / 'pkgconfig'
)

# Install man page (if exists)
# install_man('man/{{name}}.1', install_dir: 'share/man/man1')

# ============================================================================
# Summary
# ============================================================================

summary = {
  'Project': meson.project_name(),
  'Version': meson.project_version(),
  'C Compiler': cc.get_id(),
  'Build Type': build_type,
  'Shared Library': 'yes',
  'Static Library': 'yes',
  'Tests': 'yes',
  'Documentation': 'no'
}

print('Build Configuration:')
foreach key, val : summary
  print('  ' + key + ': ' + val)
endforeach