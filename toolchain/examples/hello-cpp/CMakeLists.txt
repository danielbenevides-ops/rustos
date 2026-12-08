cmake_minimum_required(VERSION 3.20)
project(hello-cpp LANGUAGES CXX)

# Set C++ standard
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# Executable
add_executable(hello-cpp src/main.cpp)

# Target properties
set_target_properties(hello-cpp PROPERTIES
    OUTPUT_NAME "hello-cpp"
    POSITION_INDEPENDENT_CODE ON
    CXX_STANDARD 17
    CXX_STANDARD_REQUIRED ON
)

# Install
install(TARGETS hello-cpp
    RUNTIME DESTINATION bin
)

# Cross-compilation friendly settings
if(CMAKE_CROSSCOMPILING)
    message(STATUS "Cross-compiling for ${CMAKE_SYSTEM_PROCESSOR}")
    set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)
endif()

# Testing
enable_testing()
add_test(NAME hello-cpp-test
    COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:hello-cpp>
    COMMAND_ARGS "test-arg1" "test-arg2"
)