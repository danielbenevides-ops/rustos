#!/bin/bash
# RustOS Cross-Compilation Toolchain Build Script
# Builds complete cross-compilation toolchain for multiple architectures
# Usage: ./build-toolchain.sh [target] [stage]
#   target: all, x86_64, aarch64, riscv64, ppc64le, s390x
#   stage: all, musl, llvm, gcc, rust, sysroot, qemu, cargo, pkgconfig, cmake

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TOOLCHAIN_ROOT="$(dirname "$SCRIPT_DIR")"
CONFIG_FILE="$TOOLCHAIN_ROOT/config.toml"

# Default values
TARGET="${1:-all}"
STAGE="${2:-all}"
JOBS="${JOBS:-$(nproc)}"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warning() { echo -e "${YELLOW}[WARNING]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# Parse config.toml for target configurations
parse_target_config() {
    local target=$1
    # This is a simplified parser - in production, use a proper TOML parser
    case $target in
        x86_64)
            TRIPLE="x86_64-unknown-linux-musl"
            GCC_TRIPLE="x86_64-linux-musl"
            LLVM_TRIPLE="x86_64-pc-linux-gnu"
            QEMU_ARCH="x86_64"
            CPU="x86-64"
            ENDIAN="little"
            ;;
        aarch64)
            TRIPLE="aarch64-unknown-linux-musl"
            GCC_TRIPLE="aarch64-linux-musl"
            LLVM_TRIPLE="aarch64-linux-gnu"
            QEMU_ARCH="aarch64"
            CPU="cortex-a57"
            ENDIAN="little"
            ;;
        riscv64)
            TRIPLE="riscv64gc-unknown-linux-musl"
            GCC_TRIPLE="riscv64-linux-musl"
            LLVM_TRIPLE="riscv64-linux-gnu"
            QEMU_ARCH="riscv64"
            CPU="generic-rv64"
            ENDIAN="little"
            ;;
        ppc64le)
            TRIPLE="powerpc64le-unknown-linux-musl"
            GCC_TRIPLE="powerpc64le-linux-musl"
            LLVM_TRIPLE="powerpc64le-linux-gnu"
            QEMU_ARCH="ppc64le"
            CPU="power9"
            ENDIAN="little"
            ;;
        s390x)
            TRIPLE="s390x-unknown-linux-musl"
            GCC_TRIPLE="s390x-linux-musl"
            LLVM_TRIPLE="s390x-linux-gnu"
            QEMU_ARCH="s390x"
            CPU="z13"
            ENDIAN="big"
            ;;
        *)
            log_error "Unknown target: $target"
            exit 1
            ;;
    esac
    export TRIPLE GCC_TRIPLE LLVM_TRIPLE QEMU_ARCH CPU ENDIAN
}

# Setup environment variables
setup_env() {
    export TOOLCHAIN_ROOT
    export BUILD_DIR="$TOOLCHAIN_ROOT/build"
    export INSTALL_DIR="$TOOLCHAIN_ROOT/install"
    export SOURCE_DIR="$TOOLCHAIN_ROOT/src"
    export PATH="$INSTALL_DIR/bin:$PATH"
    export PKG_CONFIG_PATH="$INSTALL_DIR/lib/pkgconfig:$INSTALL_DIR/share/pkgconfig"
    export PKG_CONFIG_LIBDIR="$INSTALL_DIR/lib/pkgconfig:$INSTALL_DIR/share/pkgconfig"
    export PKG_CONFIG_SYSROOT_DIR="$INSTALL_DIR"
    mkdir -p "$BUILD_DIR" "$INSTALL_DIR" "$SOURCE_DIR"
}

# Stage 1: musl-cross-make
build_musl_cross() {
    local target=$1
    parse_target_config "$target"
    log_info "Building musl-cross-make for $target ($TRIPLE)"

    local musl_dir="$SOURCE_DIR/musl-cross-make"
    local output_dir="$TOOLCHAIN_ROOT/musl-cross/output/$target"

    if [[ ! -d "$musl_dir" ]]; then
        log_info "Cloning musl-cross-make..."
        git clone https://github.com/richfelker/musl-cross-make.git "$musl_dir"
    fi

    cd "$musl_dir"
    git pull origin master

    cat > "config-$target.mak" << EOF
TARGET = $GCC_TRIPLE
OUTPUT = $output_dir
DL_CMD = wget -c -q -O
GCC_VER = 13.2.0
BINUTILS_VER = 2.42
MUSL_VER = 1.2.5
LINUX_VER = 6.6
GMP_VER = 6.3.0
MPFR_VER = 4.2.1
MPC_VER = 1.3.1
ISL_VER = 0.26
COMMON_CONFIG += --disable-nls --disable-multilib
GCC_CONFIG += --enable-languages=c,c++ --disable-libssp --disable-libquadmath --disable-libsanitizer
BINUTILS_CONFIG += --enable-deterministic-archives
EOF

    log_info "Building musl-cross toolchain for $target..."
    make -j"$JOBS" -f "config-$target.mak" install

    log_success "musl-cross-make for $target completed"
}

# Stage 2: LLVM/Clang
build_llvm() {
    local target=$1
    parse_target_config "$target"
    log_info "Building LLVM/Clang for $target ($LLVM_TRIPLE)"

    local llvm_dir="$SOURCE_DIR/llvm-project"
    local build_dir="$BUILD_DIR/llvm-$target"
    local install_dir="$INSTALL_DIR/llvm-$target"

    if [[ ! -d "$llvm_dir" ]]; then
        log_info "Cloning LLVM..."
        git clone --branch release/18.x --depth 1 https://github.com/llvm/llvm-project.git "$llvm_dir"
    fi

    mkdir -p "$build_dir"
    cd "$build_dir"

    cmake "$llvm_dir/llvm" \
        -DCMAKE_INSTALL_PREFIX="$install_dir" \
        -DCMAKE_BUILD_TYPE=Release \
        -DLLVM_TARGETS_TO_BUILD="X86;AArch64;RISCV;PowerPC;SystemZ" \
        -DLLVM_ENABLE_PROJECTS="clang;lld;compiler-rt;libcxx;libcxxabi;libunwind;polly" \
        -DLLVM_INCLUDE_TESTS=OFF \
        -DLLVM_INCLUDE_EXAMPLES=OFF \
        -DLLVM_INCLUDE_DOCS=OFF \
        -DLLVM_ENABLE_ASSERTIONS=OFF \
        -DCLANG_DEFAULT_CXX_STDLIB=libc++ \
        -DCLANG_DEFAULT_RTLIB=compiler-rt \
        -DCLANG_DEFAULT_UNWINDLIB=libunwind \
        -DLIBCXX_ENABLE_STATIC=ON \
        -DLIBCXX_ENABLE_SHARED=OFF \
        -DLIBCXXABI_ENABLE_STATIC=ON \
        -DLIBCXXABI_ENABLE_SHARED=OFF \
        -DLIBUNWIND_ENABLE_STATIC=ON \
        -DLIBUNWIND_ENABLE_SHARED=OFF \
        -DCOMPILER_RT_BUILD_SANITIZERS=OFF \
        -DCOMPILER_RT_BUILD_XRAY=OFF \
        -DCOMPILER_RT_BUILD_LIBFUZZER=OFF \
        -DCOMPILER_RT_BUILD_PROFILE=OFF \
        -DCMAKE_CROSSCOMPILING=ON \
        -DCMAKE_SYSROOT="$INSTALL_DIR/sysroot/$target" \
        -DCMAKE_C_COMPILER_TARGET="$LLVM_TRIPLE" \
        -DCMAKE_CXX_COMPILER_TARGET="$LLVM_TRIPLE" \
        -DCMAKE_ASM_COMPILER_TARGET="$LLVM_TRIPLE"

    cmake --build . -j"$JOBS" --target install

    log_success "LLVM/Clang for $target completed"
}

# Stage 3: GCC cross-compilation
build_gcc() {
    local target=$1
    parse_target_config "$target"
    log_info "Building GCC cross-compiler for $target ($GCC_TRIPLE)"

    local gcc_dir="$SOURCE_DIR/gcc"
    local build_dir="$BUILD_DIR/gcc-$target"
    local install_dir="$INSTALL_DIR/gcc-$target"

    # Download sources if not present
    mkdir -p "$SOURCE_DIR/gcc-sources"
    cd "$SOURCE_DIR/gcc-sources"

    local urls=(
        "https://ftp.gnu.org/gnu/gcc/gcc-13.2.0/gcc-13.2.0.tar.xz"
        "https://ftp.gnu.org/gnu/binutils/binutils-2.42.tar.xz"
        "https://ftp.gnu.org/gnu/glibc/glibc-2.39.tar.xz"
        "https://ftp.gnu.org/gnu/gmp/gmp-6.3.0.tar.xz"
        "https://ftp.gnu.org/gnu/mpfr/mpfr-4.2.1.tar.xz"
        "https://ftp.gnu.org/gnu/mpc/mpc-1.3.1.tar.gz"
        "https://ftp.gnu.org/gnu/isl/isl-0.26.tar.xz"
    )

    for url in "${urls[@]}"; do
        file=$(basename "$url")
        if [[ ! -f "$file" ]]; then
            wget -c "$url"
        fi
    done

    # Extract sources
    for file in *.tar.*; do
        tar -xf "$file" -C "$gcc_dir" --strip-components=1 2>/dev/null || true
    done

    # Build binutils first
    mkdir -p "$build_dir/binutils"
    cd "$build_dir/binutils"
    "$SOURCE_DIR/gcc-sources/binutils-2.42/configure" \
        --target="$GCC_TRIPLE" \
        --prefix="$install_dir" \
        --disable-nls \
        --disable-multilib \
        --enable-deterministic-archives \
        --with-sysroot="$INSTALL_DIR/sysroot/$target"
    make -j"$JOBS"
    make install

    # Build gcc stage 1
    mkdir -p "$build_dir/gcc-stage1"
    cd "$build_dir/gcc-stage1"
    "$SOURCE_DIR/gcc-sources/gcc-13.2.0/configure" \
        --target="$GCC_TRIPLE" \
        --prefix="$install_dir" \
        --disable-nls \
        --disable-multilib \
        --disable-libssp \
        --disable-libquadmath \
        --disable-libsanitizer \
        --disable-werror \
        --enable-languages=c \
        --enable-threads=posix \
        --enable-tls \
        --enable-__cxa_atexit \
        --enable-clocale=gnu \
        --enable-gnu-indirect-function \
        --with-system-zlib \
        --with-sysroot="$INSTALL_DIR/sysroot/$target" \
        --with-gmp="$install_dir" \
        --with-mpfr="$install_dir" \
        --with-mpc="$install_dir" \
        --with-isl="$install_dir" \
        --without-headers
    make -j"$JOBS" all-gcc
    make install-gcc

    # Build glibc
    mkdir -p "$build_dir/glibc"
    cd "$build_dir/glibc"
    "$SOURCE_DIR/gcc-sources/glibc-2.39/configure" \
        --host="$GCC_TRIPLE" \
        --prefix="$install_dir" \
        --with-headers="$INSTALL_DIR/sysroot/$target/usr/include" \
        --disable-multilib \
        --enable-kernel=4.19 \
        --enable-stack-protector=strong \
        libc_cv_forced_unwind=yes \
        libc_cv_c_cleanup=yes
    make -j"$JOBS"
    make install

    # Build gcc stage 2
    cd "$build_dir/gcc-stage1"
    make -j"$JOBS" all-target-libgcc
    make install-target-libgcc

    log_success "GCC cross-compiler for $target completed"
}

# Stage 4: Rust cross-compilation
build_rust() {
    local target=$1
    parse_target_config "$target"
    log_info "Setting up Rust cross-compilation for $target ($TRIPLE)"

    # Install rustup if not present
    if ! command -v rustup &> /dev/null; then
        log_info "Installing rustup..."
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
        source "$HOME/.cargo/env"
    fi

    # Add target
    rustup target add "$TRIPLE"

    # Create cargo config
    local cargo_config_dir="$TOOLCHAIN_ROOT/cargo"
    mkdir -p "$cargo_config_dir"
    cat > "$cargo_config_dir/config-$target.toml" << EOF
[target.$TRIPLE]
linker = "$GCC_TRIPLE-gcc"
ar = "$GCC_TRIPLE-ar"
runner = "qemu-$QEMU_ARCH"

[build]
target = "$TRIPLE"

[target.$TRIPLE]
rustflags = [
    "-C", "linker=$GCC_TRIPLE-gcc",
    "-C", "ar=$GCC_TRIPLE-ar",
    "-L", "$INSTALL_DIR/sysroot/$target/usr/lib",
    "-L", "$INSTALL_DIR/sysroot/$target/lib"
]
EOF

    log_success "Rust cross-compilation setup for $target completed"
}

# Stage 5: Sysroot generation
build_sysroot() {
    local target=$1
    parse_target_config "$target"
    log_info "Generating sysroot for $target"

    local sysroot_dir="$INSTALL_DIR/sysroot/$target"
    mkdir -p "$sysroot_dir"/{usr/include,usr/lib,lib,usr/share/pkgconfig,usr/lib/pkgconfig}

    # Copy headers from musl-cross output
    local musl_output="$TOOLCHAIN_ROOT/musl-cross/output/$target"
    if [[ -d "$musl_output" ]]; then
        cp -r "$musl_output/$GCC_TRIPLE/include/"* "$sysroot_dir/usr/include/" 2>/dev/null || true
        cp -r "$musl_output/$GCC_TRIPLE/lib/"* "$sysroot_dir/usr/lib/" 2>/dev/null || true
        cp -r "$musl_output/$GCC_TRIPLE/lib/"* "$sysroot_dir/lib/" 2>/dev/null || true
    fi

    # Copy GCC headers and libs
    local gcc_install="$INSTALL_DIR/gcc-$target"
    if [[ -d "$gcc_install" ]]; then
        cp -r "$gcc_install/$GCC_TRIPLE/include/"* "$sysroot_dir/usr/include/" 2>/dev/null || true
        cp -r "$gcc_install/$GCC_TRIPLE/lib/"* "$sysroot_dir/usr/lib/" 2>/dev/null || true
        cp -r "$gcc_install/$GCC_TRIPLE/lib/"* "$sysroot_dir/lib/" 2>/dev/null || true
    fi

    # Copy LLVM libc++ headers and libs
    local llvm_install="$INSTALL_DIR/llvm-$target"
    if [[ -d "$llvm_install" ]]; then
        cp -r "$llvm_install/include/"* "$sysroot_dir/usr/include/" 2>/dev/null || true
        cp -r "$llvm_install/lib/"* "$sysroot_dir/usr/lib/" 2>/dev/null || true
    fi

    # Generate pkg-config files
    generate_pkgconfig "$target" "$sysroot_dir"

    log_success "Sysroot for $target generated at $sysroot_dir"
}

generate_pkgconfig() {
    local target=$1
    local sysroot_dir=$2
    parse_target_config "$target"

    # Create pkg-config wrapper
    cat > "$TOOLCHAIN_ROOT/pkgconfig/pkg-config-$target.sh" << EOF
#!/bin/bash
# pkg-config cross-wrapper for $target
export PKG_CONFIG_LIBDIR="$sysroot_dir/usr/lib/pkgconfig:$sysroot_dir/usr/share/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR="$sysroot_dir"
export PKG_CONFIG_PATH=""
exec pkg-config "\$@"
EOF
    chmod +x "$TOOLCHAIN_ROOT/pkgconfig/pkg-config-$target.sh"

    # Generate basic pkg-config files for system libraries
    cat > "$sysroot_dir/usr/lib/pkgconfig/libc.pc" << EOF
prefix=$sysroot_dir/usr
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: libc
Description: C standard library
Version: 1.2.5
Libs: -L\${libdir} -lc
Cflags: -I\${includedir}
EOF

    cat > "$sysroot_dir/usr/lib/pkgconfig/libm.pc" << EOF
prefix=$sysroot_dir/usr
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: libm
Description: Math library
Version: 1.2.5
Libs: -L\${libdir} -lm
Cflags: -I\${includedir}
EOF

    cat > "$sysroot_dir/usr/lib/pkgconfig/libpthread.pc" << EOF
prefix=$sysroot_dir/usr
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: libpthread
Description: POSIX threads library
Version: 1.2.5
Libs: -L\${libdir} -lpthread
Cflags: -I\${includedir}
EOF

    cat > "$sysroot_dir/usr/lib/pkgconfig/librt.pc" << EOF
prefix=$sysroot_dir/usr
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: librt
Description: Real-time library
Version: 1.2.5
Libs: -L\${libdir} -lrt
Cflags: -I\${includedir}
EOF

    cat > "$sysroot_dir/usr/lib/pkgconfig/libdl.pc" << EOF
prefix=$sysroot_dir/usr
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: libdl
Description: Dynamic linking library
Version: 1.2.5
Libs: -L\${libdir} -ldl
Cflags: -I\${includedir}
EOF
}

# Stage 6: QEMU user-mode emulation
build_qemu() {
    local target=$1
    parse_target_config "$target"
    log_info "Building QEMU user-mode for $target ($QEMU_ARCH)"

    local qemu_dir="$SOURCE_DIR/qemu"
    local build_dir="$BUILD_DIR/qemu-$target"
    local install_dir="$INSTALL_DIR/qemu-$target"

    if [[ ! -d "$qemu_dir" ]]; then
        log_info "Cloning QEMU..."
        git clone --branch stable-9.0 --depth 1 https://gitlab.com/qemu-project/qemu.git "$qemu_dir"
    fi

    mkdir -p "$build_dir"
    cd "$build_dir"

    "$qemu_dir/configure" \
        --target-list="${QEMU_ARCH}-linux-user" \
        --prefix="$install_dir" \
        --enable-linux-user \
        --disable-system \
        --disable-kvm \
        --disable-xen \
        --disable-debug-info \
        --enable-tcg \
        --static

    make -j"$JOBS"
    make install

    # Create symlinks for easier access
    ln -sf "$install_dir/bin/qemu-$QEMU_ARCH" "$INSTALL_DIR/bin/qemu-$QEMU_ARCH"

    log_success "QEMU user-mode for $target completed"
}

# Stage 7: Cargo cross-config
build_cargo_config() {
    local target=$1
    parse_target_config "$target"
    log_info "Generating Cargo cross-config for $target"

    local cargo_dir="$TOOLCHAIN_ROOT/cargo"
    mkdir -p "$cargo_dir"

    cat > "$cargo_dir/config-$target.toml" << EOF
[target.$TRIPLE]
linker = "$GCC_TRIPLE-gcc"
ar = "$GCC_TRIPLE-ar"
runner = "qemu-$QEMU_ARCH"

[build]
target = "$TRIPLE"

[target.$TRIPLE]
rustflags = [
    "-C", "linker=$GCC_TRIPLE-gcc",
    "-C", "ar=$GCC_TRIPLE-ar",
    "-L", "$INSTALL_DIR/sysroot/$target/usr/lib",
    "-L", "$INSTALL_DIR/sysroot/$target/lib",
    "--sysroot", "$INSTALL_DIR/sysroot/$target"
]

[env]
CC_${TRIPLE//-/_} = "$GCC_TRIPLE-gcc"
CXX_${TRIPLE//-/_} = "$GCC_TRIPLE-g++"
AR_${TRIPLE//-/_} = "$GCC_TRIPLE-ar"
RANLIB_${TRIPLE//-/_} = "$GCC_TRIPLE-ranlib"
EOF

    # Create global cargo config
    cat > "$cargo_dir/config.toml" << EOF
# RustOS Cross-Compilation Cargo Configuration
# Include this in your project's .cargo/config.toml or set CARGO_CONFIG

[target.x86_64-unknown-linux-musl]
linker = "x86_64-linux-musl-gcc"
ar = "x86_64-linux-musl-ar"
runner = "qemu-x86_64"

[target.aarch64-unknown-linux-musl]
linker = "aarch64-linux-musl-gcc"
ar = "aarch64-linux-musl-ar"
runner = "qemu-aarch64"

[target.riscv64gc-unknown-linux-musl]
linker = "riscv64-linux-musl-gcc"
ar = "riscv64-linux-musl-ar"
runner = "qemu-riscv64"

[target.powerpc64le-unknown-linux-musl]
linker = "powerpc64le-linux-musl-gcc"
ar = "powerpc64le-linux-musl-ar"
runner = "qemu-ppc64le"

[target.s390x-unknown-linux-musl]
linker = "s390x-linux-musl-gcc"
ar = "s390x-linux-musl-ar"
runner = "qemu-s390x"

[build]
jobs = $JOBS

[net]
git-fetch-with-cli = true

[registry]
crates-io = "sparse+https://index.crates.io/"
EOF

    log_success "Cargo cross-config for $target generated"
}

# Stage 8: pkg-config cross-wrapper
build_pkgconfig_wrapper() {
    local target=$1
    parse_target_config "$target"
    log_info "Creating pkg-config cross-wrapper for $target"

    local sysroot_dir="$INSTALL_DIR/sysroot/$target"
    local wrapper="$TOOLCHAIN_ROOT/pkgconfig/pkg-config-$target"

    cat > "$wrapper" << 'EOF'
#!/bin/bash
# pkg-config cross-compilation wrapper
# Usage: pkg-config-<target> [options] <package>...

TARGET="${0##*pkg-config-}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TOOLCHAIN_ROOT="$(dirname "$SCRIPT_DIR")"
SYSROOT="$TOOLCHAIN_ROOT/install/sysroot/$TARGET"

export PKG_CONFIG_LIBDIR="$SYSROOT/usr/lib/pkgconfig:$SYSROOT/usr/share/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR="$SYSROOT"
export PKG_CONFIG_PATH=""

# Find the real pkg-config
REAL_PKG_CONFIG="${PKG_CONFIG_REAL:-pkg-config}"
exec "$REAL_PKG_CONFIG" "$@"
EOF

    chmod +x "$wrapper"

    # Create symlinks for each target
    for t in x86_64 aarch64 riscv64 ppc64le s390x; do
        ln -sf "pkg-config-$t" "$TOOLCHAIN_ROOT/pkgconfig/pkg-config-$t" 2>/dev/null || true
    done

    log_success "pkg-config cross-wrapper for $target created"
}

# Stage 9: CMake cross-toolchain files
build_cmake_toolchain() {
    local target=$1
    parse_target_config "$target"
    log_info "Generating CMake toolchain file for $target"

    local cmake_dir="$TOOLCHAIN_ROOT/cmake"
    mkdir -p "$cmake_dir"

    local sysroot_dir="$INSTALL_DIR/sysroot/$target"
    local gcc_install="$INSTALL_DIR/gcc-$target"
    local llvm_install="$INSTALL_DIR/llvm-$target"

    # Determine compiler paths
    local cc="$gcc_install/bin/$GCC_TRIPLE-gcc"
    local cxx="$gcc_install/bin/$GCC_TRIPLE-g++"
    local ar="$gcc_install/bin/$GCC_TRIPLE-ar"
    local ranlib="$gcc_install/bin/$GCC_TRIPLE-ranlib"
    local strip="$gcc_install/bin/$GCC_TRIPLE-strip"
    local objcopy="$gcc_install/bin/$GCC_TRIPLE-objcopy"
    local objdump="$gcc_install/bin/$GCC_TRIPLE-objdump"
    local as="$gcc_install/bin/$GCC_TRIPLE-as"

    # Fallback to LLVM if GCC not available
    if [[ ! -f "$cc" ]]; then
        cc="$llvm_install/bin/clang --target=$LLVM_TRIPLE --sysroot=$sysroot_dir"
        cxx="$llvm_install/bin/clang++ --target=$LLVM_TRIPLE --sysroot=$sysroot_dir"
        ar="$llvm_install/bin/llvm-ar"
        ranlib="$llvm_install/bin/llvm-ranlib"
        strip="$llvm_install/bin/llvm-strip"
        objcopy="$llvm_install/bin/llvm-objcopy"
        objdump="$llvm_install/bin/llvm-objdump"
        as="$llvm_install/bin/clang --target=$LLVM_TRIPLE --sysroot=$sysroot_dir"
    fi

    cat > "$cmake_dir/toolchain-$target.cmake" << EOF
# CMake Toolchain for $target ($TRIPLE)
# Usage: cmake -DCMAKE_TOOLCHAIN_FILE=$cmake_dir/toolchain-$target.cmake ..

set(CMAKE_SYSTEM_NAME Linux)
set(CMAKE_SYSTEM_PROCESSOR $target)

# Compiler configuration
set(CMAKE_C_COMPILER $cc)
set(CMAKE_CXX_COMPILER $cxx)
set(CMAKE_ASM_COMPILER $as)
set(CMAKE_AR $ar)
set(CMAKE_RANLIB $ranlib)
set(CMAKE_STRIP $strip)
set(CMAKE_OBJCOPY $objcopy)
set(CMAKE_OBJDUMP $objdump)

# Sysroot configuration
set(CMAKE_SYSROOT $sysroot_dir)
set(CMAKE_FIND_ROOT_PATH $sysroot_dir)
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)

# Compiler flags
set(CMAKE_C_FLAGS "\${CMAKE_C_FLAGS} --sysroot=$sysroot_dir" CACHE STRING "" FORCE)
set(CMAKE_CXX_FLAGS "\${CMAKE_CXX_FLAGS} --sysroot=$sysroot_dir" CACHE STRING "" FORCE)
set(CMAKE_ASM_FLAGS "\${CMAKE_ASM_FLAGS} --sysroot=$sysroot_dir" CACHE STRING "" FORCE)

# Linker flags
set(CMAKE_EXE_LINKER_FLAGS "\${CMAKE_EXE_LINKER_FLAGS} --sysroot=$sysroot_dir" CACHE STRING "" FORCE)
set(CMAKE_SHARED_LINKER_FLAGS "\${CMAKE_SHARED_LINKER_FLAGS} --sysroot=$sysroot_dir" CACHE STRING "" FORCE)
set(CMAKE_MODULE_LINKER_FLAGS "\${CMAKE_MODULE_LINKER_FLAGS} --sysroot=$sysroot_dir" CACHE STRING "" FORCE)

# Target triple
set(CMAKE_C_COMPILER_TARGET $LLVM_TRIPLE)
set(CMAKE_CXX_COMPILER_TARGET $LLVM_TRIPLE)
set(CMAKE_ASM_COMPILER_TARGET $LLVM_TRIPLE)

# pkg-config
set(PKG_CONFIG_EXECUTABLE $TOOLCHAIN_ROOT/pkgconfig/pkg-config-$target)
set(ENV{PKG_CONFIG_LIBDIR} "$sysroot_dir/usr/lib/pkgconfig:$sysroot_dir/usr/share/pkgconfig")
set(ENV{PKG_CONFIG_SYSROOT_DIR} "$sysroot_dir")

# Prevent CMake from trying to run target binaries
set(CMAKE_TRY_COMPILE_TARGET_TYPE STATIC_LIBRARY)

# Qt5/Qt6 cross-compilation support
set(QT_HOST_PATH $INSTALL_DIR/qt-host)

# Python cross-compilation support
set(PYTHON_EXECUTABLE $INSTALL_DIR/bin/python3)

# Disable testing for cross-compilation
set(BUILD_TESTING OFF CACHE BOOL "" FORCE)
EOF

    log_success "CMake toolchain for $target generated at $cmake_dir/toolchain-$target.cmake"
}

# Stage 10: CI integration
build_ci() {
    log_info "Generating CI configuration for multi-arch builds"

    local ci_dir="$TOOLCHAIN_ROOT/ci"
    mkdir -p "$ci_dir"

    # GitHub Actions workflow
    cat > "$ci_dir/build-multiarch.yml" << 'EOF'
name: RustOS Cross-Compilation Toolchain Build

on:
  push:
    branches: [main, develop]
  pull_request:
    branches: [main, develop]
  workflow_dispatch:
    inputs:
      target:
        description: 'Target architecture'
        required: false
        default: 'all'
        type: choice
        options:
          - all
          - x86_64
          - aarch64
          - riscv64
          - ppc64le
          - s390x
      stage:
        description: 'Build stage'
        required: false
        default: 'all'
        type: choice
        options:
          - all
          - musl
          - llvm
          - gcc
          - rust
          - sysroot
          - qemu
          - cargo
          - pkgconfig
          - cmake

jobs:
  build:
    runs-on: ubuntu-latest
    strategy:
      fail-fast: false
      matrix:
        include:
          - target: x86_64
            docker_image: ubuntu:22.04
          - target: aarch64
            docker_image: ubuntu:22.04
          - target: riscv64
            docker_image: ubuntu:22.04
          - target: ppc64le
            docker_image: ubuntu:22.04
          - target: s390x
            docker_image: ubuntu:22.04
    container:
      image: ${{ matrix.docker_image }}
    steps:
      - name: Install dependencies
        run: |
          apt-get update && apt-get install -y \
            build-essential \
            git \
            wget \
            curl \
            python3 \
            cmake \
            ninja-build \
            pkg-config \
            libssl-dev \
            zlib1g-dev \
            libgmp-dev \
            libmpfr-dev \
            libmpc-dev \
            libisl-dev \
            texinfo \
            bison \
            flex \
            gperf \
            qemu-user-static \
            binfmt-support

      - name: Checkout toolchain
        uses: actions/checkout@v4
        with:
          path: rustos-toolchain

      - name: Build toolchain
        working-directory: rustos-toolchain
        run: |
          chmod +x scripts/build-toolchain.sh
          ./scripts/build-toolchain.sh ${{ matrix.target }} ${{ github.event.inputs.stage || 'all' }}

      - name: Upload artifacts
        uses: actions/upload-artifact@v4
        with:
          name: toolchain-${{ matrix.target }}
          path: |
            install/
            cargo/config.toml
            cmake/toolchain-${{ matrix.target }}.cmake
          retention-days: 7

  test:
    needs: build
    runs-on: ubuntu-latest
    strategy:
      fail-fast: false
      matrix:
        include:
          - target: x86_64
            runner: qemu-x86_64
          - target: aarch64
            runner: qemu-aarch64
          - target: riscv64
            runner: qemu-riscv64
          - target: ppc64le
            runner: qemu-ppc64le
          - target: s390x
            runner: qemu-s390x
    steps:
      - name: Download artifacts
        uses: actions/download-artifact@v4
        with:
          name: toolchain-${{ matrix.target }}
          path: toolchain

      - name: Test cross-compilation
        run: |
          export PATH="$PWD/toolchain/install/bin:$PATH"
          export CARGO_CONFIG="$PWD/toolchain/cargo/config.toml"
          
          # Test C compilation
          echo 'int main() { return 0; }' > test.c
          ${{ matrix.target }}-linux-musl-gcc -o test test.c
          ${{ matrix.runner }} ./test
          
          # Test C++ compilation
          echo 'int main() { return 0; }' > test.cpp
          ${{ matrix.target }}-linux-musl-g++ -o test test.cpp
          ${{ matrix.runner }} ./test

      - name: Test Rust cross-compilation
        run: |
          export PATH="$PWD/toolchain/install/bin:$PATH"
          rustup target add ${{ matrix.target }}-unknown-linux-musl
          cargo build --target ${{ matrix.target }}-unknown-linux-musl --manifest-path test-rust/Cargo.toml

  release:
    needs: [build, test]
    if: github.event_name == 'push' && startsWith(github.ref, 'refs/tags/')
    runs-on: ubuntu-latest
    steps:
      - name: Download all artifacts
        uses: actions/download-artifact@v4
        with:
          path: artifacts

      - name: Create release package
        run: |
          cd artifacts
          tar -czf rustos-toolchain-${{ github.ref_name }}.tar.gz *
          
      - name: Upload release
        uses: softprops/action-gh-release@v2
        with:
          files: artifacts/rustos-toolchain-${{ github.ref_name }}.tar.gz
EOF

    # Docker Compose for local CI
    cat > "$ci_dir/docker-compose.yml" << 'EOF'
version: '3.8'

services:
  build-x86_64:
    image: ubuntu:22.04
    volumes:
      - ../:/workspace
    working_dir: /workspace/rustos/toolchain
    command: ./scripts/build-toolchain.sh x86_64 all

  build-aarch64:
    image: ubuntu:22.04
    platform: linux/arm64
    volumes:
      - ../:/workspace
    working_dir: /workspace/rustos/toolchain
    command: ./scripts/build-toolchain.sh aarch64 all

  build-riscv64:
    image: ubuntu:22.04
    platform: linux/riscv64
    volumes:
      - ../:/workspace
    working_dir: /workspace/rustos/toolchain
    command: ./scripts/build-toolchain.sh riscv64 all

  build-ppc64le:
    image: ubuntu:22.04
    platform: linux/ppc64le
    volumes:
      - ../:/workspace
    working_dir: /workspace/rustos/toolchain
    command: ./scripts/build-toolchain.sh ppc64le all

  build-s390x:
    image: ubuntu:22.04
    platform: linux/s390x
    volumes:
      - ../:/workspace
    working_dir: /workspace/rustos/toolchain
    command: ./scripts/build-toolchain.sh s390x all
EOF

    # GitLab CI
    cat > "$ci_dir/.gitlab-ci.yml" << 'EOF'
stages:
  - build
  - test
  - package
  - deploy

variables:
  TOOLCHAIN_ROOT: "$CI_PROJECT_DIR/rustos/toolchain"
  JOBS: "4"

build:x86_64:
  stage: build
  image: ubuntu:22.04
  script:
    - apt-get update && apt-get install -y build-essential git wget curl python3 cmake ninja-build pkg-config libssl-dev zlib1g-dev libgmp-dev libmpfr-dev libmpc-dev libisl-dev texinfo bison flex gperf qemu-user-static binfmt-support
    - chmod +x $TOOLCHAIN_ROOT/scripts/build-toolchain.sh
    - $TOOLCHAIN_ROOT/scripts/build-toolchain.sh x86_64 all
  artifacts:
    paths:
      - $TOOLCHAIN_ROOT/install/
      - $TOOLCHAIN_ROOT/cargo/config.toml
      - $TOOLCHAIN_ROOT/cmake/toolchain-x86_64.cmake
    expire_in: 1 week

build:aarch64:
  stage: build
  image: ubuntu:22.04
  script:
    - apt-get update && apt-get install -y build-essential git wget curl python3 cmake ninja-build pkg-config libssl-dev zlib1g-dev libgmp-dev libmpfr-dev libmpc-dev libisl-dev texinfo bison flex gperf qemu-user-static binfmt-support
    - chmod +x $TOOLCHAIN_ROOT/scripts/build-toolchain.sh
    - $TOOLCHAIN_ROOT/scripts/build-toolchain.sh aarch64 all
  artifacts:
    paths:
      - $TOOLCHAIN_ROOT/install/
      - $TOOLCHAIN_ROOT/cargo/config.toml
      - $TOOLCHAIN_ROOT/cmake/toolchain-aarch64.cmake
    expire_in: 1 week

build:riscv64:
  stage: build
  image: ubuntu:22.04
  script:
    - apt-get update && apt-get install -y build-essential git wget curl python3 cmake ninja-build pkg-config libssl-dev zlib1g-dev libgmp-dev libmpfr-dev libmpc-dev libisl-dev texinfo bison flex gperf qemu-user-static binfmt-support
    - chmod +x $TOOLCHAIN_ROOT/scripts/build-toolchain.sh
    - $TOOLCHAIN_ROOT/scripts/build-toolchain.sh riscv64 all
  artifacts:
    paths:
      - $TOOLCHAIN_ROOT/install/
      - $TOOLCHAIN_ROOT/cargo/config.toml
      - $TOOLCHAIN_ROOT/cmake/toolchain-riscv64.cmake
    expire_in: 1 week

build:ppc64le:
  stage: build
  image: ubuntu:22.04
  script:
    - apt-get update && apt-get install -y build-essential git wget curl python3 cmake ninja-build pkg-config libssl-dev zlib1g-dev libgmp-dev libmpfr-dev libmpc-dev libisl-dev texinfo bison flex gperf qemu-user-static binfmt-support
    - chmod +x $TOOLCHAIN_ROOT/scripts/build-toolchain.sh
    - $TOOLCHAIN_ROOT/scripts/build-toolchain.sh ppc64le all
  artifacts:
    paths:
      - $TOOLCHAIN_ROOT/install/
      - $TOOLCHAIN_ROOT/cargo/config.toml
      - $TOOLCHAIN_ROOT/cmake/toolchain-ppc64le.cmake
    expire_in: 1 week

build:s390x:
  stage: build
  image: ubuntu:22.04
  script:
    - apt-get update && apt-get install -y build-essential git wget curl python3 cmake ninja-build pkg-config libssl-dev zlib1g-dev libgmp-dev libmpfr-dev libmpc-dev libisl-dev texinfo bison flex gperf qemu-user-static binfmt-support
    - chmod +x $TOOLCHAIN_ROOT/scripts/build-toolchain.sh
    - $TOOLCHAIN_ROOT/scripts/build-toolchain.sh s390x all
  artifacts:
    paths:
      - $TOOLCHAIN_ROOT/install/
      - $TOOLCHAIN_ROOT/cargo/config.toml
      - $TOOLCHAIN_ROOT/cmake/toolchain-s390x.cmake
    expire_in: 1 week

test:cross:
  stage: test
  needs:
    - build:x86_64
    - build:aarch64
    - build:riscv64
    - build:ppc64le
    - build:s390x
  image: ubuntu:22.04
  script:
    - for target in x86_64 aarch64 riscv64 ppc64le s390x; do
        export PATH="$TOOLCHAIN_ROOT/install/bin:$PATH"
        echo 'int main() { return 0; }' > test.c
        ${target}-linux-musl-gcc -o test test.c
        qemu-${target} ./test
      done
  artifacts:
    reports:
      junit: test-results.xml

package:
  stage: package
  needs: [test:cross]
  image: ubuntu:22.04
  script:
    - cd $TOOLCHAIN_ROOT
    - tar -czf rustos-toolchain-${CI_COMMIT_TAG:-${CI_COMMIT_SHORT_SHA}}.tar.gz install/ cargo/ cmake/ pkgconfig/
  artifacts:
    paths:
      - $TOOLCHAIN_ROOT/rustos-toolchain-*.tar.gz
    expire_in: 1 month

deploy:
  stage: deploy
  needs: [package]
  image: alpine:latest
  script:
    - apk add --no-cache curl
    - curl -X POST -H "Authorization: Bearer $DEPLOY_TOKEN" -F "file=@$TOOLCHAIN_ROOT/rustos-toolchain-${CI_COMMIT_TAG:-${CI_COMMIT_SHORT_SHA}}.tar.gz" $DEPLOY_URL
  only:
    - tags
EOF

    log_success "CI configuration generated"
}

# Main build function
build_all() {
    local targets=()

    if [[ "$TARGET" == "all" ]]; then
        targets=(x86_64 aarch64 riscv64 ppc64le s390x)
    else
        targets=("$TARGET")
    fi

    local stages=()
    if [[ "$STAGE" == "all" ]]; then
        stages=(musl llvm gcc rust sysroot qemu cargo pkgconfig cmake ci)
    else
        IFS=',' read -ra stages <<< "$STAGE"
    fi

    setup_env

    for target in "${targets[@]}"; do
        log_info "=== Building for target: $target ==="

        for stage in "${stages[@]}"; do
            case $stage in
                musl)
                    build_musl_cross "$target"
                    ;;
                llvm)
                    build_llvm "$target"
                    ;;
                gcc)
                    build_gcc "$target"
                    ;;
                rust)
                    build_rust "$target"
                    ;;
                sysroot)
                    build_sysroot "$target"
                    ;;
                qemu)
                    build_qemu "$target"
                    ;;
                cargo)
                    build_cargo_config "$target"
                    ;;
                pkgconfig)
                    build_pkgconfig_wrapper "$target"
                    ;;
                cmake)
                    build_cmake_toolchain "$target"
                    ;;
                ci)
                    build_ci
                    ;;
                *)
                    log_warning "Unknown stage: $stage"
                    ;;
            esac
        done

        log_success "=== Target $target completed ==="
    done

    log_success "All builds completed successfully!"
}

# Print usage
usage() {
    cat << EOF
Usage: $0 [TARGET] [STAGE]

TARGET:
  all          - Build for all targets (default)
  x86_64       - Build for x86_64
  aarch64      - Build for aarch64
  riscv64      - Build for riscv64
  ppc64le      - Build for ppc64le
  s390x        - Build for s390x

STAGE:
  all          - Build all stages (default)
  musl         - musl-cross-make only
  llvm         - LLVM/Clang only
  gcc          - GCC cross-compiler only
  rust         - Rust cross-compilation setup only
  sysroot      - Sysroot generation only
  qemu         - QEMU user-mode only
  cargo        - Cargo cross-config only
  pkgconfig    - pkg-config wrapper only
  cmake        - CMake toolchain files only
  ci           - CI configuration only

Examples:
  $0                           # Build everything for all targets
  $0 x86_64                    # Build everything for x86_64
  $0 aarch64 gcc,llvm          # Build GCC and LLVM for aarch64
  $0 all musl,gcc,sysroot      # Build musl, GCC, and sysroot for all targets
EOF
}

# Handle arguments
case "${1:-}" in
    -h|--help|help)
        usage
        exit 0
        ;;
    *)
        build_all
        ;;
esac