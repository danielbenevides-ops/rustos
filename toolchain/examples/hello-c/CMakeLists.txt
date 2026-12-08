cmake_minimum_required(VERSION 3.20)
project(hello-c LANGUAGES C)

# Set C standard
set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)
set(CMAKE_C_EXTENSIONS OFF)

# Executable
add_executable(hello-c src/main.c)

# Target properties
set_target_properties(hello-c PROPERTIES
    OUTPUT_NAME "hello-c"
    POSITION_INDEPENDENT_CODE ON
)

# Install
install(TARGETS hello-c
    RUNTIME DESTINATION bin
)

# Cross-compilation friendly settings
if(CMAKE_CROSSCOMPILING)
    message(STATUS "Cross-compiling for ${CMAKE_SYSTEM_PROCESSOR}")
    # Disable find_package for cross-compilation unless explicitly needed
    set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)
endif()

# Testing
enable_testing()
add_test(NAME hello-c-test
    COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:hello-c>
    COMMAND_ARGS "test-arg"
)