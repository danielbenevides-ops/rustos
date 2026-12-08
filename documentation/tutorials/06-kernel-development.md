# RUSTOS Kernel Development — Video Tutorial Script (12 min)

---

## Metadata
- **Title:** Rust-for-Linux Kernel Development on RUSTOS
- **Duration:** 12 minutes
- **Target Audience:** Kernel developers, Rust enthusiasts, driver writers
- **Prerequisites:** RUSTOS installed, Rust toolchain, basic kernel knowledge
- **Script Version:** 1.0

---

## Structure Overview
| Segment | Time | Content |
|---------|------|---------|
| 0:00–1:00 | Intro & Rust-for-Linux Overview |
| 1:00–2:30 | Environment Setup (rustup, bindgen, kernel source) |
| 2:30–4:30 | Kernel Module Development (Hello World) |
| 4:30–6:30 | Out-of-Tree Module Workflow |
| 6:30–8:30 | Kernel Config (make menuconfig, rust options) |
| 8:30–10:30 | Cross-Compilation (x86_64 → aarch64) |
| 10:30–12:00 | Testing, Debugging & Upstreaming |

---

## Segment 1: Introduction & Rust-for-Linux Overview (0:00–1:00)

### Narration
> "Rust-for-Linux brings memory-safe Rust code into the Linux kernel. RUSTOS ships with a kernel configured for Rust support (CONFIG_RUST=y). We'll set up the toolchain, write a kernel module in Rust, build it out-of-tree, and cross-compile for ARM."

### Screen Recording Cues
- [ ] Show kernel version: `uname -r` (e.g., `6.8.0-rustos1`)
- [ ] Show Rust in kernel config: `grep CONFIG_RUST /boot/config-$(uname -r)`
- [ ] Show `rustc --version` and `bindgen --version`
- [ ] Mention: RUSTOS kernel includes `rust` toolchain in build deps

### Commands to Run
```bash
# Check kernel and Rust support
uname -r
grep CONFIG_RUST /boot/config-$(uname -r)

# Check toolchain
rustc --version
bindgen --version
cargo --version

# Kernel source location
ls /usr/src/linux-$(uname -r)/
```

### Expected Output
```
# uname -r
6.8.0-rustos1

# grep CONFIG_RUST /boot/config-6.8.0-rustos1
CONFIG_RUST=y
CONFIG_RUST_PROC_MACROS=y
CONFIG_SAMPLES_RUST=y

# rustc --version
rustc 1.76.0 (07dca489a 2024-01-15)

# bindgen --version
bindgen 0.68.1
```

### Troubleshooting Tips
- **CONFIG_RUST not set:** Recompile kernel with `make menuconfig` → Kernel hacking → Rust support
- **Rust version mismatch:** Kernel requires specific rustc version — check `Documentation/rust/requirements.rst` in kernel source
- **bindgen not found:** `sudo xbps-install bindgen clang`

---

## Segment 2: Environment Setup (1:00–2:30)

### Narration
> "We need: kernel headers, Rust toolchain with correct target, bindgen for C bindings, and the kernel's Rust stdlib. RUSTOS packages these as `linux-headers`, `rust`, `bindgen`, `clang`. Let's verify and set up a workspace."

### Screen Recording Cues
- [ ] Install deps: `sudo xbps-install linux-headers rust bindgen clang`
- [ ] Show kernel build directory: `/usr/src/linux-$(uname -r)/`
- [ ] Show Rust stdlib for kernel: `rustup target add x86_64-unknown-linux-gnu` (host) and `x86_64-unknown-none` (kernel)
- [ ] Create project dir: `~/kernel-rust/hello/`

### Commands to Run
```bash
# Install dependencies
sudo xbps-install linux-headers rust bindgen clang lld

# Add Rust targets (kernel uses no_std)
rustup target add x86_64-unknown-none
# For cross-compile later:
rustup target add aarch64-unknown-none

# Verify kernel source
ls /usr/src/linux-$(uname -r)/
# Should see: Makefile, Kconfig, rust/, samples/rust/, scripts/

# Create workspace
mkdir -p ~/kernel-rust/hello
cd ~/kernel-rust/hello
```

### Expected Output
```
# rustup target add x86_64-unknown-none
info: downloading component 'rust-std' for 'x86_64-unknown-none'
info: installing component 'rust-std' for 'x86_64-unknown-none'
  24.3 MiB /  24.3 MiB (100 %)   15.2 MiB/s in  1s ETA:  0s

# ls /usr/src/linux-6.8.0-rustos1/rust/
bindings  helpers  kernel  macros  alloc.rs  core.rs  ...
```

### Troubleshooting Tips
- **Kernel headers mismatch:** Ensure `linux-headers` version matches running kernel (`uname -r`)
- **rust-std not available:** Use `rustup toolchain install nightly` — kernel may need nightly features
- **bindgen version:** Kernel requires specific bindgen — check `rust/bindings/bindgen.toml` in kernel source

---

## Segment 3: Kernel Module Development — Hello World (2:30–4:30)

### Narration
> "Let's write a minimal Rust kernel module. Kernel modules use `no_std`, `kernel` crate, and the `module!` macro. We'll create `Cargo.toml`, `src/lib.rs`, and a `Makefile` that uses the kernel's build system."

### Screen Recording Cues
- [ ] Create `Cargo.toml` with `kernel` crate dependency
- [ ] Create `src/lib.rs` with `module!`, `init`, `exit`
- [ ] Create `Makefile` using kernel's `M=$(PWD)` build
- [ ] Build: `make -C /usr/src/linux-$(uname -r) M=$(PWD)`
- [ ] Load: `sudo insmod hello.ko`
- [ ] Check: `dmesg | tail`, `lsmod | grep hello`
- [ ] Unload: `sudo rmmod hello`

### Commands to Run
```bash
cd ~/kernel-rust/hello

# Cargo.toml
cat > Cargo.toml << 'EOF'
[package]
name = "hello"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
kernel = { path = "/usr/src/linux-$(uname -r)/rust/kernel" }
# Or if kernel crate published:
# kernel = { version = "0.1", features = ["v6_8"] }
EOF

# src/lib.rs
mkdir -p src
cat > src/lib.rs << 'EOF'
use kernel::prelude::*;
use kernel::module;

module! {
    type: Hello,
    name: "hello",
    author: "RUSTOS Developer",
    description: "Rust kernel module hello world",
    license: "GPL",
}

struct Hello;

impl kernel::Module for Hello {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Hello from Rust kernel module!\n");
        Ok(Hello)
    }
}

impl Drop for Hello {
    fn drop(&mut self) {
        pr_info!("Goodbye from Rust kernel module!\n");
    }
}
EOF

# Makefile
cat > Makefile << 'EOF'
# Kernel build directory
KDIR := /usr/src/linux-$(shell uname -r)

# Module name
obj-m := hello.o

# Rust module — kernel build system handles Cargo
# Just need to ensure rust toolchain available

all:
	$(MAKE) -C $(KDIR) M=$(PWD) modules

clean:
	$(MAKE) -C $(KDIR) M=$(PWD) clean

install:
	$(MAKE) -C $(KDIR) M=$(PWD) modules_install

.PHONY: all clean install
EOF

# Build
make

# Load module
sudo insmod hello.ko

# Check output
dmesg -T | tail -5
lsmod | grep hello

# Unload
sudo rmmod hello
dmesg -T | tail -3
```

### Expected Output
```
# make
make -C /usr/src/linux-6.8.0-rustos1 M=/home/user/kernel-rust/hello modules
  CC [M]  /home/user/kernel-rust/hello/hello.o
  RUSTC [M]  /home/user/kernel-rust/hello/hello.o
  MODPOST [M]  /home/user/kernel-rust/hello/Module.symvers
  CC [M]  /home/user/kernel-rust/hello/hello.mod.o
  LD [M]  /home/user/kernel-rust/hello/hello.ko

# sudo insmod hello.ko
# dmesg -T | tail -5
[Jan 15 14:30:12] hello: Hello from Rust kernel module!

# lsmod | grep hello
hello        16384  0

# sudo rmmod hello
# dmesg -T | tail -3
[Jan 15 14:30:25] hello: Goodbye from Rust kernel module!
```

### Troubleshooting Tips
- **"kernel crate not found":** Ensure `Cargo.toml` path points to `/usr/src/linux-$(uname -r)/rust/kernel`
- **Rust version mismatch:** Kernel may require specific rustc — check `rust/toolchain.toml` in kernel source
- **Module license:** Must be GPL-compatible for `module!` macro — use `license: "GPL"` or `"GPL v2"`
- **No `pr_info` output:** Check `dmesg -w` for live, or `journalctl -k` if journald running

---

## Segment 4: Out-of-Tree Module Workflow (4:30–6:30)

### Narration
> "Real modules need: proper Cargo workspace, bindings to C headers via bindgen, device driver patterns, and packaging. Let's build a more complete example: a character device driver with ioctl."

### Screen Recording Cues
- [ ] Show workspace structure: `Cargo.toml` (workspace), `hello-driver/`, `hello-bindings/`
- [ ] Show bindgen wrapper: `bindings.h` → `build.rs` generates `bindings.rs`
- [ ] Show driver: `file_operations`, `cdev`, `device_create`
- [ ] Build with `make` (kernel build system invokes Cargo)
- [ ] Test with userspace program

### Commands to Run
```bash
cd ~/kernel-rust
mkdir -p hello-driver/src hello-bindings

# Workspace Cargo.toml
cat > Cargo.toml << 'EOF'
[workspace]
members = ["hello-bindings", "hello-driver"]
resolver = "2"

[profile.release]
strip = true
lto = true
codegen-units = 1
panic = "abort"
EOF

# Bindings crate
cat > hello-bindings/Cargo.toml << 'EOF'
[package]
name = "hello-bindings"
version = "0.1.0"
edition = "2021"
build = "build.rs"

[lib]
name = "hello_bindings"

[build-dependencies]
bindgen = "0.68"
EOF

# hello-bindings/build.rs
cat > hello-bindings/build.rs << 'EOF'
use std::env;
use std::path::PathBuf;

fn main() {
    let kernel_dir = env::var("KERNEL_DIR").unwrap_or_else(|_| {
        format!("/usr/src/linux-{}", env::var("KERNEL_RELEASE").unwrap_or_else(|_| "6.8.0-rustos1".to_string()))
    });

    let bindings = bindgen::Builder::default()
        .header("wrapper.h")
        .clang_arg(format!("-I{kernel_dir}/include"))
        .clang_arg(format!("-I{kernel_dir}/arch/x86/include"))
        .clang_arg(format!("-I{kernel_dir}/arch/x86/include/generated"))
        .clang_arg("-D__KERNEL__")
        .clang_arg("-D__linux__")
        .allowlist_function("cdev_.*")
        .allowlist_function("device_.*")
        .allowlist_function("class_.*")
        .allowlist_type("file_operations")
        .allowlist_type("cdev")
        .allowlist_type("device")
        .allowlist_type("class")
        .generate()
        .expect("Unable to generate bindings");

    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap());
    bindings
        .write_to_file(out_path.join("bindings.rs"))
        .expect("Couldn't write bindings");
}
EOF

# hello-bindings/wrapper.h
cat > hello-bindings/wrapper.h << 'EOF'
#include <linux/cdev.h>
#include <linux/device.h>
#include <linux/fs.h>
#include <linux/uaccess.h>
EOF

# hello-bindings/src/lib.rs
cat > hello-bindings/src/lib.rs << 'EOF'
#![no_std]
include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
EOF

# Driver crate
cat > hello-driver/Cargo.toml << 'EOF'
[package]
name = "hello-driver"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
kernel = { path = "/usr/src/linux-6.8.0-rustos1/rust/kernel" }
hello-bindings = { path = "../hello-bindings" }
EOF

# hello-driver/src/lib.rs (simplified char driver)
cat > hello-driver/src/lib.rs << 'EOF'
use kernel::prelude::*;
use kernel::cdev::{Cdev, FileOperations};
use kernel::device::{Device, DeviceRegistration};
use kernel::fs::{File, IoctlCommand, IoctlNr};
use kernel::module;
use kernel::str::CString;

use hello_bindings::*;

module! {
    type: HelloDriver,
    name: "hello_driver",
    author: "RUSTOS Developer",
    description: "Rust char device driver example",
    license: "GPL",
}

const HELLO_MAGIC: u8 = b'H';
const HELLO_IOCTL_GREET: IoctlNr = 0x01;

struct HelloDriver {
    _cdev: Cdev,
    _device: DeviceRegistration,
}

impl kernel::Module for HelloDriver {
    fn init(_name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        // Create character device
        let cdev = Cdev::new(<Self as FileOperations>::new)?;
        let dev_t = cdev.add("hello", 1)?;

        // Create device class and device node
        let class = kernel::class::Class::new("hello")?;
        let device = Device::new(&class, dev_t, None, "hello")?;

        pr_info!("Hello driver loaded: /dev/hello\n");

        Ok(HelloDriver {
            _cdev: cdev,
            _device: device.into(),
        })
    }
}

impl FileOperations for HelloDriver {
    kernel::declare_file_operations!();

    fn open(_file: &File, _inode: &kernel::inode::Inode) -> Result {
        pr_info!("hello: device opened\n");
        Ok(())
    }

    fn release(_file: &File, _inode: &kernel::inode::Inode) -> Result {
        pr_info!("hello: device closed\n");
        Ok(())
    }

    fn ioctl(_file: &File, _cmd: u32, _arg: u64) -> Result<i32> {
        pr_info!("hello: ioctl called\n");
        Ok(0)
    }
}

impl Drop for HelloDriver {
    fn drop(&mut self) {
        pr_info!("Hello driver unloaded\n");
    }
}
EOF

# Build driver
cd ~/kernel-rust/hello-driver
make -C /usr/src/linux-$(uname -r) M=$(PWD) modules

# Load and test
sudo insmod hello_driver.ko
ls -l /dev/hello
dmesg -T | tail -3
sudo rmmod hello_driver
```

### Expected Output
```
# make -C /usr/src/linux-6.8.0-rustos1 M=/home/user/kernel-rust/hello-driver modules
  CC [M]  /home/user/kernel-rust/hello-driver/hello_driver.o
  RUSTC [M]  /home/user/kernel-rust/hello-driver/hello_driver.o
  ...
  LD [M]  /home/user/kernel-rust/hello-driver/hello_driver.ko

# sudo insmod hello_driver.ko
# ls -l /dev/hello
crw------- 1 root root 240, 0 Jan 15 14:35 /dev/hello

# dmesg -T | tail -3
[Jan 15 14:35:12] hello_driver: Hello driver loaded: /dev/hello
```

### Troubleshooting Tips
- **bindgen failures:** Ensure `KERNEL_DIR` and `KERNEL_RELEASE` env vars set correctly
- **Missing kernel symbols:** Add to `allowlist_function`/`allowlist_type` in `build.rs`
- **Cdev not found:** Check kernel config `CONFIG_CDEV=y`
- **Device node not created:** udev rule may be needed — check `/etc/udev/rules.d/`

---

## Segment 5: Kernel Config (make menuconfig) (6:30–8:30)

### Narration
> "Kernel configuration controls what's built-in, modular, or disabled. RUSTOS uses `make menuconfig` (or `nconfig`). We'll enable Rust options, debug features, and driver configs."

### Screen Recording Cues
- [ ] Run `make menuconfig` in kernel source
- [ ] Navigate: Kernel hacking → Rust support
- [ ] Show: `CONFIG_RUST`, `CONFIG_RUST_PROC_MACROS`, `CONFIG_SAMPLES_RUST`
- [ ] Enable: `CONFIG_DEBUG_INFO`, `CONFIG_KALLSYMS_ALL`, `CONFIG_DEBUG_KERNEL`
- [ ] Show search (`/`) for options
- [ ] Save `.config`, build kernel: `make -j$(nproc)`

### Commands to Run
```bash
cd /usr/src/linux-$(uname -r)

# Configure (run as root or with sudo for .config write)
sudo make menuconfig
# Or: sudo make nconfig

# Search for Rust options (/)
# CONFIG_RUST=y
# CONFIG_RUST_PROC_MACROS=y
# CONFIG_SAMPLES_RUST=y

# Debug options
# CONFIG_DEBUG_INFO=y
# CONFIG_DEBUG_INFO_BTF=y
# CONFIG_KALLSYMS_ALL=y
# CONFIG_DEBUG_KERNEL=y
# CONFIG_DEBUG_SLAB=y

# Build kernel
sudo make -j$(nproc)

# Install (updates /boot, grub)
sudo make modules_install install

# Update grub
sudo grub-mkconfig -o /boot/grub/grub.cfg

# Reboot into new kernel
reboot
```

### Expected Output
```
# make menuconfig
# (TUI opens — navigate with arrows, Enter, Space, / for search)

# After save and build:
  CHK     include/config/kernel.release
  CHK     include/generated/uapi/linux/version.h
  ...
  RUSTC   rust/kernel/built-in.a
  RUSTC   rust/kernel/built-in.o
  ...
  Building modules, stage 2.
  MODPOST 1247 modules
  ...
  Kernel: arch/x86/boot/bzImage is ready
  Building modules.
  Building modules, stage 2.
  MODPOST 1247 modules

# make modules_install install
  INSTALL /boot/vmlinuz-6.8.0-rustos1
  INSTALL /boot/System.map-6.8.0-rustos1
  INSTALL /boot/config-6.8.0-rustos1
  DEPMOD  6.8.0-rustos1
```

### Troubleshooting Tips
- **Config not saving:** Run as root or `sudo make menuconfig` — writes to `.config` in kernel dir
- **Build fails:** Check `make -j1` for serial output, look for first error
- **Rust options not showing:** Ensure `rust-toolchain.toml` exists in kernel source, `rustup` has correct target
- **Boot fails:** Keep old kernel — GRUB menu shows all installed kernels

---

## Segment 6: Cross-Compilation (8:30–10:30)

### Narration
> "Cross-compile x86_64 kernel modules for aarch64 (Raspberry Pi, ARM servers). We'll set up aarch64 toolchain, kernel headers, and build our hello module for ARM."

### Screen Recording Cues
- [ ] Install cross toolchain: `sudo xbps-install cross-aarch64-linux-gnu`
- [ ] Get aarch64 kernel headers (or build kernel for ARM)
- [ ] Set `ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu-`
- [ ] Build module: `make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- -C <kernel-src> M=$(PWD)`
- [ ] Verify: `file hello.ko` shows ARM64
- [ ] Test on ARM device (or QEMU)

### Commands to Run
```bash
# Install cross-compilation toolchain
sudo xbps-install cross-aarch64-linux-gnu

# Option 1: Use RUSTOS aarch64 kernel headers package
sudo xbps-install linux-headers-aarch64

# Option 2: Build aarch64 kernel from source
cd /usr/src/linux-$(uname -r)
sudo make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- defconfig
sudo make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- -j$(nproc) headers_install
# Headers in usr/include/

# Build module for aarch64
cd ~/kernel-rust/hello
make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- \
    -C /usr/src/linux-$(uname -r) M=$(PWD) modules

# Verify architecture
file hello.ko

# For Rust modules — need Rust target
rustup target add aarch64-unknown-none

# Cargo config for cross-compile
mkdir -p .cargo
cat > .cargo/config.toml << 'EOF'
[target.aarch64-unknown-none]
linker = "aarch64-linux-gnu-ld"
rustflags = [
    "-C", "link-arg=--eh-frame-hdr",
    "-C", "link-arg=-z", "link-arg=max-page-size=4096",
]
EOF

# Rebuild with Cargo (kernel build system handles this if configured)
make ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- \
    -C /usr/src/linux-$(uname -r) M=$(PWD) clean modules

# Verify
file hello.ko
```

### Expected Output
```
# file hello.ko
hello.ko: ELF 64-bit LSB relocatable, ARM aarch64, version 1 (SYSV), BuildID=sha1=..., not stripped

# vs x86_64:
# hello.ko: ELF 64-bit LSB relocatable, x86-64, version 1 (SYSV), BuildID=sha1=..., not stripped
```

### Troubleshooting Tips
- **Rust target not found:** `rustup target add aarch64-unknown-none` — may need nightly
- **Linker errors:** Ensure `aarch64-linux-gnu-ld` in PATH (from `cross-aarch64-linux-gnu`)
- **Kernel headers mismatch:** Cross-compile kernel first, use its `usr/include/` for headers
- **Module version magic:** `vermagic` must match target kernel — build against same kernel source
- **QEMU testing:** `qemu-aarch64 -L /usr/aarch64-linux-gnu/ /path/to/module` (userspace only)

---

## Segment 7: Testing, Debugging & Upstreaming (10:30–12:00)

### Narration
> "Test with `kselftest`, debug with `gdb` + QEMU, and contribute upstream. We'll run kernel self-tests, show KGDB setup, and outline the Rust-for-Linux contribution process."

### Screen Recording Cues
- [ ] Run kselftest for Rust: `make -C /usr/src/linux kselftest-rust`
- [ ] Show KGDB: kernel param `kgdboc=ttyS0,115200`, connect gdb
- [ ] Show `cargo test` in kernel crate (host tests)
- [ ] Outline upstreaming: Linux kernel mailing list, `rust-for-linux` repo, `b4` tool
- [ ] Show `scripts/clang-tools/gen_compile_commands.py` for IDE support

### Commands to Run
```bash
# Run Rust kselftests
cd /usr/src/linux-$(uname -r)
make -C tools/testing/selftests/rust TARGETS="x86_64" run_tests

# Or all kselftests
make kselftest

# KGDB setup (add to kernel cmdline in GRUB)
# kgdboc=ttyS0,115200 kgdbwait

# Generate compile_commands.json for rust-analyzer
cd /usr/src/linux-$(uname -r)
python3 scripts/clang-tools/gen_compile_commands.py

# Check Rust code style
cd rust/kernel
cargo fmt --check
cargo clippy

# Upstream contribution workflow
# 1. Fork https://github.com/Rust-for-Linux/linux
# 2. Create branch, make changes
# 3. git format-patch --cover-letter -o patches/
# 4. b4 send patches/ --to rust-for-linux@vger.kernel.org
```

### Expected Output
```
# make -C tools/testing/selftests/rust run_tests
  TEST    rust/atomic
  TEST    rust/mutex
  TEST    rust/spinlock
  ...
  PASS: all tests passed

# python3 scripts/clang-tools/gen_compile_commands.py
Generated compile_commands.json for rust-analyzer
```

### Troubleshooting Tips
- **kselftest not found:** Install `linux-tools` package or build from kernel source
- **KGDB not connecting:** Check serial port permissions, `kgdboc` param matches hardware
- **rust-analyzer not working:** Ensure `compile_commands.json` in kernel root, rust-analyzer linked to nightly
- **Patch rejected:** Follow Linux kernel coding style, use `scripts/checkpatch.pl`, respond to review feedback

---

## Post-Video Resources

### Links to Show in Description
- Rust-for-Linux Guide: https://rust-for-linux.com/
- Kernel Rust Documentation: https://docs.kernel.org/rust/
- Linux Kernel Mailing List: https://lore.kernel.org/rust-for-linux/
- b4 Tool: https://b4.docs.kernel.org/
- Kernel Self-Tests: https://kselftest.wiki.kernel.org/
- KGDB Documentation: https://www.kernel.org/doc/html/latest/dev-tools/kgdb.html
- RUSTOS Kernel Config: https://github.com/rustos/kernel-config

### Common Issues FAQ
1. **"Rust crate not found"** — Kernel source must have `rust/` directory with `Cargo.toml`
2. **"bindgen version mismatch"** — Use bindgen version specified in `rust/bindings/bindgen.toml`
3. **"Module won't load: vermagic mismatch"** — Build against exact target kernel source
4. **"Cross-compile linker errors"** — Ensure `CROSS_COMPILE` prefix matches installed toolchain
5. **"KGDB not stopping"** — Add `kgdbwait` to kernel cmdline for early break

---

## Production Notes
- **B-roll:** Terminal showing `make menuconfig` navigation, `dmesg` output on module load
- **Graphics:** Rust-for-Linux architecture diagram (kernel crate, bindings, stdlib)
- **Callouts:** "🦀 Rust in kernel = no CVE class of memory bugs" on intro
- **Chapters:** YouTube timestamps per segment
- **Thumbnail:** "Rust Kernel Dev" + Tux + Rust logo + terminal