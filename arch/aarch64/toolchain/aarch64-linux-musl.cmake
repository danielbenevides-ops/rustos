# CMake toolchain file for cross-compiling to aarch64-linux-musl
# Usage: cmake -DCMAKE_TOOLCHAIN_FILE=aarch64-linux-musl.cmake ...

set(CMAKE_SYSTEM_NAME Linux)
set(CMAKE_SYSTEM_PROCESSOR aarch64)

# Cross-compiler
set(CMAKE_C_COMPILER aarch64-linux-musl-gcc)
set(CMAKE_CXX_COMPILER aarch64-linux-musl-g++)
set(CMAKE_ASM_COMPILER aarch64-linux-musl-gcc)
set(CMAKE_AR aarch64-linux-musl-ar)
set(CMAKE_NM aarch64-linux-musl-nm)
set(CMAKE_RANLIB aarch64-linux-musl-ranlib)
set(CMAKE_STRIP aarch64-linux-musl-strip)
set(CMAKE_OBJCOPY aarch64-linux-musl-objcopy)
set(CMAKE_OBJDUMP aarch64-linux-musl-objdump)
set(CMAKE_READELF aarch64-linux-musl-readelf)

# Target environment
set(CMAKE_FIND_ROOT_PATH /usr/aarch64-linux-musl)
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)

# Compiler flags
set(CMAKE_C_FLAGS "-O2 -pipe -fno-plt -fexceptions -fstack-protector-strong -fstack-clash-protection -fcf-protection" CACHE STRING "C flags")
set(CMAKE_CXX_FLAGS "-O2 -pipe -fno-plt -fexceptions -fstack-protector-strong -fstack-clash-protection -fcf-protection" CACHE STRING "CXX flags")
set(CMAKE_EXE_LINKER_FLAGS "-Wl,-O1,--sort-common,--as-needed,-z,relro,-z,now" CACHE STRING "Linker flags")
set(CMAKE_SHARED_LINKER_FLAGS "-Wl,-O1,--sort-common,--as-needed,-z,relro,-z,now" CACHE STRING "Shared linker flags")
set(CMAKE_MODULE_LINKER_FLAGS "-Wl,-O1,--sort-common,--as-needed,-z,relro,-z,now" CACHE STRING "Module linker flags")

# pkg-config
set(PKG_CONFIG_EXECUTABLE aarch64-linux-musl-pkg-config)
set(ENV{PKG_CONFIG_PATH} "/usr/aarch64-linux-musl/lib/pkgconfig:/usr/aarch64-linux-musl/share/pkgconfig")
set(ENV{PKG_CONFIG_LIBDIR} "/usr/aarch64-linux-musl/lib/pkgconfig:/usr/aarch64-linux-musl/share/pkgconfig")

# Qt6
set(Qt6_DIR /usr/aarch64-linux-musl/lib/cmake/Qt6)

# Rust
set(ENV{CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER} "aarch64-linux-musl-gcc")
set(ENV{CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS} "-C target-feature=+neon,+fp-armv8,+strict-align -C linker=clang -C link-arg=-fuse-ld=lld")

# Install prefix
set(CMAKE_INSTALL_PREFIX /usr/aarch64-linux-musl CACHE PATH "Install prefix")