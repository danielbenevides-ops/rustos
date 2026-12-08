# RUSTOS riscv64 OpenSBI Configuration
# Build configuration for OpenSBI firmware

# Platform
PLATFORM = generic
PLATFORM_RISCV_XLEN = 64
PLATFORM_RISCV_ISA = rv64imafdc
PLATFORM_RISCV_ABI = lp64d

# Build type
BUILD_TYPE = release

# Debug
DEBUG = 0

# Enable SBI extensions
SBI_EXT_0_1 = y
SBI_EXT_0_2 = y
SBI_EXT_0_3 = y
SBI_EXT_0_4 = y
SBI_EXT_0_5 = y
SBI_EXT_0_6 = y
SBI_EXT_0_7 = y
SBI_EXT_0_8 = y
SBI_EXT_0_9 = y
SBI_EXT_0_10 = y

# Enable SBI HSM extension
SBI_EXT_HSM = y

# Enable SBI PMU extension
SBI_EXT_PMU = y

# Enable SBI SRST extension
SBI_EXT_SRST = y

# Enable SBI DBGN extension
SBI_EXT_DBGN = y

# Enable SBI SUSP extension
SBI_EXT_SUSP = y

# Enable SBI CPPC extension
SBI_EXT_CPPC = y

# Enable SBI NACS extension
SBI_EXT_NACS = y

# Firmware base address
FW_BASE = 0x80000000

# Firmware text offset
FW_TEXT_OFFSET = 0x0

# Firmware payload
FW_PAYLOAD_PATH = $(FW_PAYLOAD_IMAGE)
FW_PAYLOAD_OFFSET = 0x0
FW_PAYLOAD_ALIGN = 0x1000

# Enable jump to payload
FW_JUMP = y
FW_JUMP_ADDR = 0x80200000
FW_JUMP_FDT_ADDR = 0x80000000

# Enable log
LOG_LEVEL = 1

# Enable console
CONSOLE = y

# Console device
CONSOLE_DEVICE = uart8250
CONSOLE_UART8250_BASE = 0x10000000
CONSOLE_UART8250_REG_SHIFT = 2
CONSOLE_UART8250_REG_WIDTH = 1
CONSOLE_UART8250_BAUDRATE = 115200
CONSOLE_UART8250_INPUT_FREQ = 18432000

# Enable PLIC
PLIC = y
PLIC_BASE = 0x0c000000
PLIC_SIZE = 0x4000000

# Enable CLINT
CLINT = y
CLINT_BASE = 0x02000000
CLINT_SIZE = 0x10000

# Enable PMU
PMU = y
PMU_BASE = 0x0200bff8
PMU_SIZE = 0x8

# Enable IPI
IPI = y

# Enable timer
TIMER = y

# Enable hart suspension
HART_SUSPEND = y

# Enable hart resumption
HART_RESUME = y

# Enable system reset
SYSTEM_RESET = y

# Enable vendor extension
VENDOR_EXT = y
VENDOR_EXT_ID = 0x4d4f4e44  # "MOND"

# Enable custom extension
CUSTOM_EXT = y
CUSTOM_EXT_ID = 0x4d4f4e44  # "MOND"

# Compiler flags
CFLAGS += -O2 -pipe -fno-plt -fexceptions -fstack-protector-strong -fstack-clash-protection -march=rv64gc -mabi=lp64d
ASFLAGS += -O2 -pipe -march=rv64gc -mabi=lp64d
LDFLAGS += -Wl,-O1,--sort-common,--as-needed,-z,relro,-z,now

# Cross-compiler
CROSS_COMPILE = riscv64-linux-gnu-

# Output directory
BUILD_DIR = build/platform/generic/firmware

# QEMU command line
QEMU_CMDLINE = \
  -machine virt \
  -cpu rv64 \
  -smp 4 \
  -m 4G \
  -bios $(BUILD_DIR)/fw_jump.bin \
  -drive if=none,file=rustos.img,id=hd0 \
  -device virtio-blk-pci,drive=hd0 \
  -netdev user,id=net0 \
  -device virtio-net-pci,netdev=net0 \
  -serial stdio \
  -display none

# Feature flags
FEATURE_FLAGS = \
  -D SBI_HART_MASK_MAX_BITS=128 \
  -D SBI_HART_MAX_BITS=8 \
  -D SBI_PMU_NUM_COUNTERS=29 \
  -D SBI_SRST_RESET_TYPE_MASK=0x7 \
  -D SBI_SRST_RESET_REASON_MASK=0xf \
  -D SBI_DBGN_DEBUG_ROM_ADDR=0x0 \
  -D SBI_DBGN_DEBUG_ROM_SIZE=0x0 \
  -D SBI_SUSP_SUSPEND_TYPE_MASK=0x3 \
  -D SBI_CPPC_SUBSPACE_ID_MAX=0xffff \
  -D SBI_NACS_NUM_ACCESSES=8