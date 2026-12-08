# RUSTOS aarch64 ARM Trusted Firmware (ATF) Configuration
# Build configuration for BL1, BL2, BL31

# Platform
PLAT = qemu

# Architecture
ARCH = aarch64

# Build type
BUILD_TYPE = release

# Debug
DEBUG = 0

# SPD (Secure Payload Dispatcher)
SPD = spmd

# Enable PSCI
PSCI_EXTENDED_STATE_ID = 1

# Enable EL3 exception handling
EL3_EXCEPTION_HANDLING = 1

# Enable power management
PMF = 1

# Enable runtime instrumentation
RUNTIME_INSTRUMENTATION = 0

# Enable branch predictor hardening
HARDEN_SLS_BP = 1

# Enable Spectre mitigations
SPECTRE_V2 = 1
SPECTRE_BHB = 1

# Enable MTE
ENABLE_MTE = 0

# Enable SVE
ENABLE_SVE = 0

# Enable SME
ENABLE_SME = 0

# Enable GICv3
GICV3 = 1

# Enable GICv3 ITS
GICV3_ITS = 1

# Enable GICv3 LPI
GICV3_LPI = 1

# Enable GICv3 PPI
GICV3_PPI = 1

# Enable GICv3 SGI
GICV3_SGI = 1

# Enable TSP
TSP = 0

# Enable BL32
BL32 = 0

# Enable BL33
BL33 = 1

# BL33 path (U-Boot or GRUB)
BL33_PATH = $(BL33_IMAGE)

# Enable crash reporting
CRASH_REPORTING = 1

# Enable memory protection
MEM_PROTECT = 1

# Enable stack protector
STACK_PROTECTOR = strong

# Enable FORTIFY_SOURCE
FORTIFY_SOURCE = 2

# Compiler flags
CFLAGS += -O2 -pipe -fno-plt -fexceptions -fstack-protector-strong -fstack-clash-protection -fcf-protection
ASFLAGS += -O2 -pipe
LDFLAGS += -Wl,-O1,--sort-common,--as-needed,-z,relro,-z,now

# Cross-compiler
CROSS_COMPILE = aarch64-linux-gnu-

# Output directory
BUILD_DIR = build/qemu/release

# Include platform makefile
include plat/qemu/qemu.mk