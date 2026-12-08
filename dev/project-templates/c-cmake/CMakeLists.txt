cmake_minimum_required(VERSION 3.25)
project({{name}}
  VERSION {{version}}
  LANGUAGES C
  DESCRIPTION "{{description}}"
  HOMEPAGE_URL "https://github.com/rustos/{{name}}"
)

# ============================================================================
# C Standard and Compiler Settings
# ============================================================================

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)
set(CMAKE_C_EXTENSIONS OFF)

# Build types
set(CMAKE_CONFIGURATION_TYPES "Debug;Release;RelWithDebInfo;MinSizeRel")
set(CMAKE_C_FLAGS_DEBUG "-g3 -Og -fno-omit-frame-pointer -DDEBUG")
set(CMAKE_C_FLAGS_RELEASE "-O3 -DNDEBUG -fomit-frame-pointer")
set(CMAKE_C_FLAGS_RELWITHDEBINFO "-O2 -g -DNDEBUG")
set(CMAKE_C_FLAGS_MINSIZEREL "-Os -DNDEBUG")

# Warning flags
set(COMMON_WARNING_FLAGS
    -Wall -Wextra -Wpedantic -Werror
    -Wshadow -Wcast-align -Wcast-qual -Wconversion
    -Wdouble-promotion -Wfloat-equal -Wformat=2
    -Wnull-dereference -Wstrict-prototypes
    -Wswitch-default -Wswitch-enum -Wundef -Wunused
)

# Security hardening flags
set(HARDENING_FLAGS
    -fstack-protector-strong
    -fstack-clash-protection
    -fcf-protection=full
    -D_FORTIFY_SOURCE=2
    -D_GNU_SOURCE
    -D_POSIX_C_SOURCE=200809L
)

set(CMAKE_C_FLAGS "${CMAKE_C_FLAGS} ${COMMON_WARNING_FLAGS} ${HARDENING_FLAGS}")

# Position Independent Code
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

# Link Time Optimization
set(CMAKE_INTERPROCEDURAL_OPTIMIZATION TRUE)

# ============================================================================
# Find Dependencies
# ============================================================================

find_package(PkgConfig REQUIRED)
pkg_check_modules(GLIB REQUIRED glib-2.0>=2.70)
# Add more dependencies:
# pkg_check_modules(JSON REQUIRED json-glib-1.0)
# find_package(SQLite3 REQUIRED)

find_package(Threads REQUIRED)

# Math library
find_library(M_LIB m)
if(M_LIB)
    set(EXTRA_LIBS ${M_LIB})
endif()

# ============================================================================
# Include Directories
# ============================================================================

include_directories(${CMAKE_CURRENT_SOURCE_DIR}/include ${GLIB_INCLUDE_DIRS})

# ============================================================================
# Library
# ============================================================================

# Library sources
set(LIB_SOURCES
    src/{{name}}.c
    # Add more sources here
)

# Public headers
set(LIB_HEADERS
    include/{{name}}.h
    # Add more headers here
)

# Shared library
add_library({{name}} SHARED ${LIB_SOURCES})
target_link_libraries({{name}} PUBLIC ${GLIB_LIBRARIES} Threads::Threads ${EXTRA_LIBS})
target_compile_options({{name}} PUBLIC ${GLIB_CFLAGS_OTHER})
target_include_directories({{name}} PUBLIC
    $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
    $<INSTALL_INTERFACE:include/{{name}}>
)
set_target_properties({{name}} PROPERTIES
    VERSION ${PROJECT_VERSION}
    SOVERSION ${PROJECT_VERSION_MAJOR}
    POSITION_INDEPENDENT_CODE ON
    C_VISIBILITY_PRESET hidden
    VISIBILITY_INLINES_HIDDEN ON
    SOVERSION ${PROJECT_VERSION_MAJOR}
)

# Static library
add_library({{name}}_static STATIC ${LIB_SOURCES})
target_link_libraries({{name}}_static PUBLIC ${GLIB_LIBRARIES} Threads::Threads ${EXTRA_LIBS})
target_compile_options({{name}}_static PUBLIC ${GLIB_CFLAGS_OTHER})
set_target_properties({{name}}_static PROPERTIES
    OUTPUT_NAME {{name}}
    POSITION_INDEPENDENT_CODE ON
)

# ============================================================================
# Executable
# ============================================================================

add_executable({{name}} src/main.c)
target_link_libraries({{name}} PRIVATE {{name}})
target_include_directories({{name}} PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/include)

# ============================================================================
# Tests
# ============================================================================

option(BUILD_TESTS "Build tests" ON)

if(BUILD_TESTS)
    enable_testing()
    
    set(TEST_SOURCES
        tests/test_main.c
        tests/test_{{name}}.c
    )
    
    add_executable(test-{{name}} ${TEST_SOURCES})
    target_link_libraries(test-{{name}} PRIVATE {{name}} ${GLIB_LIBRARIES} Threads::Threads ${EXTRA_LIBS})
    target_include_directories(test-{{name}} PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/include)
    
    add_test(NAME unit-tests COMMAND test-{{name}})
endif()

# ============================================================================
# Install
# ============================================================================

install(TARGETS {{name}} {{name}}_static
    EXPORT {{name}}-targets
    LIBRARY DESTINATION lib
    ARCHIVE DESTINATION lib
    RUNTIME DESTINATION bin
    INCLUDES DESTINATION include
)

install(TARGETS {{name}}
    RUNTIME DESTINATION bin
)

install(FILES ${LIB_HEADERS}
    DESTINATION include/{{name}}
)

install(EXPORT {{name}}-targets
    FILE {{name}}Config.cmake
    NAMESPACE {{name}::
    DESTINATION lib/cmake/{{name}}
)

# ============================================================================
# pkg-config
# ============================================================================

include(CMakePackageConfigHelpers)

configure_package_config_file(
    cmake/{{name}}Config.cmake.in
    ${CMAKE_CURRENT_BINARY_DIR}/{{name}}Config.cmake
    INSTALL_DESTINATION lib/cmake/{{name}}
)

# Generate .pc file
configure_file(
    ${CMAKE_CURRENT_SOURCE_DIR}/cmake/{{name}}.pc.in
    ${CMAKE_CURRENT_BINARY_DIR}/{{name}}.pc
    @ONLY
)

install(FILES ${CMAKE_CURRENT_BINARY_DIR}/{{name}}.pc
    DESTINATION lib/pkgconfig
)

# ============================================================================
# CPack for Packaging
# ============================================================================

include(CPack)
set(CPACK_GENERATOR "TXZ")
set(CPACK_PACKAGE_VERSION ${PROJECT_VERSION})
set(CPACK_PACKAGE_DESCRIPTION_SUMMARY "${PROJECT_DESCRIPTION}")
set(CPACK_PACKAGE_VENDOR "rustOS")
set(CPACK_PACKAGE_CONTACT "team@rustos.org")
set(CPACK_PACKAGE_FILE_NAME "${CPACK_PACKAGE_NAME}-${CPACK_PACKAGE_VERSION}-${CMAKE_SYSTEM_PROCESSOR}")
set(CPACK_RESOURCE_FILE_LICENSE "${CMAKE_CURRENT_SOURCE_DIR}/LICENSE")
set(CPACK_RESOURCE_FILE_README "${CMAKE_CURRENT_SOURCE_DIR}/README.md")

# ============================================================================
# Summary
# ============================================================================

message(STATUS "Project: ${PROJECT_NAME}")
message(STATUS "Version: ${PROJECT_VERSION}")
message(STATUS "C Compiler: ${CMAKE_C_COMPILER_ID}")
message(STATUS "Build Type: ${CMAKE_BUILD_TYPE}")
message(STATUS "Shared Library: YES")
message(STATUS "Static Library: YES")
message(STATUS "Tests: ${BUILD_TESTS}")