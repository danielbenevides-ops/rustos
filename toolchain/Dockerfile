# RustOS Cross-Compilation Toolchain Builder
# Multi-stage Dockerfile for building the complete toolchain

# Stage 1: Base builder with all dependencies
FROM ubuntu:22.04 AS builder

# Avoid interactive prompts
ENV DEBIAN_FRONTEND=noninteractive

# Install all build dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential \
    git \
    wget \
    curl \
    python3 \
    python3-distutils \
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
    binfmt-support \
    ca-certificates \
    xz-utils \
    file \
    patch \
    autoconf \
    automake \
    libtool \
    m4 \
    make \
    && rm -rf /var/lib/apt/lists/*

# Install Rust
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
ENV PATH="/root/.cargo/bin:${PATH}"

# Add all Rust targets
RUN rustup target add \
    x86_64-unknown-linux-musl \
    aarch64-unknown-linux-musl \
    riscv64gc-unknown-linux-musl \
    powerpc64le-unknown-linux-musl \
    s390x-unknown-linux-musl

# Set up working directory
WORKDIR /rustos/toolchain

# Copy toolchain configuration and scripts
COPY config.toml .
COPY scripts/ scripts/
COPY targets/ targets/
COPY cargo/ cargo/
COPY cmake/ cmake/
COPY pkgconfig/ pkgconfig/

# Make scripts executable
RUN chmod +x scripts/*.sh

# Stage 2: Build musl-cross-make toolchains
FROM builder AS musl-cross

# Build musl-cross toolchains for all targets
RUN for target in x86_64 aarch64 riscv64 ppc64le s390x; do \
    ./scripts/build-toolchain.sh $target musl; \
    done

# Stage 3: Build LLVM/Clang
FROM builder AS llvm

# Build LLVM for all targets
RUN for target in x86_64 aarch64 riscv64 ppc64le s390x; do \
    ./scripts/build-toolchain.sh $target llvm; \
    done

# Stage 4: Build GCC cross-compilers
FROM builder AS gcc

# Build GCC for all targets
RUN for target in x86_64 aarch64 riscv64 ppc64le s390x; do \
    ./scripts/build-toolchain.sh $target gcc; \
    done

# Stage 5: Generate sysroots
FROM builder AS sysroot

# Generate sysroots for all targets
RUN for target in x86_64 aarch64 riscv64 ppc64le s390x; do \
    ./scripts/build-toolchain.sh $target sysroot; \
    done

# Stage 6: Build QEMU
FROM builder AS qemu

# Build QEMU user-mode for all targets
RUN for target in x86_64 aarch64 riscv64 ppc64le s390x; do \
    ./scripts/build-toolchain.sh $target qemu; \
    done

# Stage 7: Final toolchain assembly
FROM ubuntu:22.04 AS final

ENV DEBIAN_FRONTEND=noninteractive

# Install runtime dependencies only
RUN apt-get update && apt-get install -y --no-install-recommends \
    qemu-user-static \
    binfmt-support \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Copy built toolchains from previous stages
COPY --from=musl-cross /rustos/toolchain/install /rustos/toolchain/install
COPY --from=llvm /rustos/toolchain/install /rustos/toolchain/install
COPY --from=gcc /rustos/toolchain/install /rustos/toolchain/install
COPY --from=sysroot /rustos/toolchain/install /rustos/toolchain/install
COPY --from=qemu /rustos/toolchain/install /rustos/toolchain/install

# Copy configuration files
COPY config.toml /rustos/toolchain/
COPY cargo/ /rustos/toolchain/cargo/
COPY cmake/ /rustos/toolchain/cmake/
COPY pkgconfig/ /rustos/toolchain/pkgconfig/
COPY scripts/ /rustos/toolchain/scripts/
COPY targets/ /rustos/toolchain/targets/

# Make scripts executable
RUN chmod +x /rustos/toolchain/scripts/*.sh
RUN chmod +x /rustos/toolchain/pkgconfig/*.sh

# Set up environment
ENV RUSTOS_TOOLCHAIN_ROOT=/rustos/toolchain
ENV PATH="/rustos/toolchain/install/bin:${PATH}"

WORKDIR /rustos/toolchain

# Default command
CMD ["/bin/bash"]