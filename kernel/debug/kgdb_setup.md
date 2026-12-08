# KGDB Setup for Rust Kernel Modules

## Overview

This document describes how to set up KGDB (Kernel GNU Debugger) for debugging Rust kernel modules.

## Kernel Configuration

Enable the following kernel config options:

```bash
CONFIG_KGDB=y
CONFIG_KGDB_SERIAL_CONSOLE=y
CONFIG_KGDB_KDB=y
CONFIG_KDB_KEYBOARD=y
CONFIG_KDB_CONTINUE_CATASTROPHIC=0
CONFIG_DEBUG_INFO=y
CONFIG_DEBUG_INFO_DWARF5=y
CONFIG_DEBUG_INFO_BTF=y
CONFIG_GDB_SCRIPTS=y
CONFIG_MAGIC_SYSRQ=y
CONFIG_MAGIC_SYSRQ_DEFAULT_ENABLE=0x1
```

For Rust modules specifically:
```bash
CONFIG_DEBUG_INFO=y
CONFIG_DEBUG_INFO_DWARF5=y
CONFIG_DEBUG_INFO_BTF=y
CONFIG_DEBUG_INFO_REDUCED=n
CONFIG_DEBUG_INFO_COMPRESSED=n
CONFIG_DEBUG_KERNEL=y
CONFIG_DEBUG_MISC=y
```

## Boot Parameters

Add to kernel command line:

```
kgdboc=ttyS0,115200 kgdbwait
```

Or for early boot debugging:
```
kgdboc=ttyS0,115200 kgdbwait kgdbcon
```

## Module Loading with Debug Symbols

### Build with Debug Info

In Cargo.toml:
```toml
[profile.dev]
debug = true
debug-assertions = true
overflow-checks = true

[profile.release]
debug = true
strip = false
```

### Load Module with Symbols

```bash
# Load module
insmod rust_driver.ko

# Or with modprobe (if installed)
modprobe rust_driver

# Verify symbols loaded
lsmod | grep rust_driver
dmesg | tail -20
```

## GDB Connection

### Method 1: Serial Console (Physical/Virtual)

1. Start QEMU with KGDB:
```bash
qemu-system-x86_64 \
    -kernel /path/to/bzImage \
    -initrd /path/to/initrd.img \
    -append "console=ttyS0 kgdboc=ttyS0,115200 kgdbwait" \
    -serial stdio \
    -gdb tcp::1234 \
    -S
```

2. Connect GDB:
```bash
gdb -ex "target remote localhost:1234" \
    -ex "add-auto-load-safe-path /path/to/kernel" \
    -ex "source /path/to/kernel/scripts/gdb/vmlinux-gdb.py" \
    /path/to/kernel/vmlinux
```

### Method 2: KDB (Keyboard Debugger)

1. Boot with `kgdboc=ttyS0,115200 kgdbwait`
2. At boot, press `SysRq+g` (or configured key) to enter KDB
3. Type `kgdb` to switch to KGDB mode
4. Connect GDB as above

## Rust-Specific GDB Commands

### Load Rust Pretty Printers

```bash
# In GDB
source /path/to/rust/src/etc/gdb_rust_pretty_printers.py
```

Or add to `.gdbinit`:
```python
python
import sys
sys.path.insert(0, '/path/to/rust/src/etc')
import gdb_rust_pretty_printers
gdb_rust_pretty_printers.register_printers(gdb.current_objfile())
end
```

### Useful Rust GDB Commands

```bash
# Print Rust backtrace
rust-bt

# Print Rust local variables
info locals

# Print Rust type
ptype variable_name

# Evaluate Rust expression
print variable_name

# Set breakpoint in Rust function
break rust_driver::init_module
break 'rust_driver::SomeStruct::method'
```

### Kernel GDB Scripts

The kernel provides helpful GDB scripts:

```bash
# Load kernel GDB scripts
source /path/to/kernel/scripts/gdb/vmlinux-gdb.py

# Available commands:
lx-dmesg              # Print kernel log
lx-lsmod              # List loaded modules
lx-cmdline            # Show kernel command line
lx-version            # Show kernel version
lx-cpu                # Show CPU info
lx-pid <pid>          # Switch to process context
lx-task-struct <addr> # Show task_struct
lx-module <name>      # Show module info
lx-per-cpu <var>      # Show per-CPU variable
```

## Debugging Rust Modules

### Module Symbol Loading

When a module is loaded, GDB automatically loads its symbols if:
1. Module was built with debug info (`debug = true`)
2. `.ko` file is in the same directory as when built
3. GDB can find the module's `.ko` file

To manually load module symbols:
```bash
# In GDB
add-symbol-file /path/to/rust_driver.ko 0xffffffffa0000000
# Where 0xffffffffa0000000 is the module's load address (from /sys/module/rust_driver/sections/.text)
```

### Getting Module Load Address

```bash
# From sysfs
cat /sys/module/rust_driver/sections/.text

# Or from dmesg
dmesg | grep rust_driver
```

### Breakpoints in Rust Code

```bash
# Function breakpoint
break rust_driver::my_function

# Method breakpoint
break 'rust_driver::MyStruct::my_method'

# Line breakpoint (if source available)
break src/driver/lib.rs:123

# Conditional breakpoint
break rust_driver::my_function if some_var == 42
```

### Inspecting Rust Data Structures

```bash
# Print enum variants
print my_enum

# Print Option
print my_option

# Print Result
print my_result

# Print Vec
print my_vec

# Print Box
print my_box

# Print Arc/Mutex
print *my_arc.lock().unwrap()
```

## QEMU + GDB Scripts

### Automated Debug Session

See `qemu_debug.sh` and `qemu_debug.ps1` for automated scripts.

### Custom QEMU Options

```bash
# With custom kernel
qemu-system-x86_64 \
    -kernel ./arch/x86/boot/bzImage \
    -initrd ./initrd.img \
    -append "root=/dev/vda rw console=ttyS0 kgdboc=ttyS0,115200 kgdbwait" \
    -drive file=./rootfs.qcow2,format=qcow2 \
    -netdev user,id=net0,hostfwd=tcp::2222-:22 \
    -device virtio-net-pci,netdev=net0 \
    -gdb tcp::1234 \
    -S \
    -nographic
```

## Troubleshooting

### GDB Can't Connect

1. Check QEMU is running with `-gdb tcp::1234 -S`
2. Verify port 1234 is not blocked
3. Try `target remote localhost:1234` in GDB

### Symbols Not Loading

1. Ensure module built with `debug = true`
2. Check `add-auto-load-safe-path` includes kernel dir
3. Manually load with `add-symbol-file`

### Breakpoints Not Hit

1. Verify module is loaded: `lsmod | grep rust_driver`
2. Check module address: `cat /sys/module/rust_driver/sections/.text`
3. Load symbols manually if needed

### Rust Pretty Printers Not Working

1. Ensure Rust toolchain installed: `rustup component add rust-src`
2. Source pretty printer script in GDB
3. Check Python version compatibility

## Remote Debugging

### SSH Tunnel

```bash
# On host
ssh -L 1234:localhost:1234 user@target

# Then connect GDB to localhost:1234
```

### VS Code Integration

Create `.vscode/launch.json`:
```json
{
    "version": "0.2.0",
    "configurations": [
        {
            "name": "Kernel Debug",
            "type": "cppdbg",
            "request": "launch",
            "program": "/path/to/kernel/vmlinux",
            "miDebuggerServerAddress": "localhost:1234",
            "miDebuggerPath": "/usr/bin/gdb",
            "cwd": "/path/to/kernel",
            "setupCommands": [
                {
                    "description": "Enable pretty printing",
                    "text": "-enable-pretty-printing",
                    "ignoreFailures": true
                },
                {
                    "description": "Load kernel scripts",
                    "text": "source /path/to/kernel/scripts/gdb/vmlinux-gdb.py",
                    "ignoreFailures": false
                },
                {
                    "description": "Load Rust printers",
                    "text": "source /path/to/rust/src/etc/gdb_rust_pretty_printers.py",
                    "ignoreFailures": true
                }
            ]
        }
    ]
}
```

## Additional Resources

- [Kernel KGDB Documentation](https://www.kernel.org/doc/html/latest/dev-tools/kgdb.html)
- [Kernel GDB Scripts](https://www.kernel.org/doc/html/latest/dev-tools/gdb-kernel-debugging.html)
- [Rust GDB Support](https://github.com/rust-lang/rust/tree/master/src/etc)
- [QEMU Documentation](https://www.qemu.org/docs/master/)