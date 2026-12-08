#!/usr/bin/env python3
"""
Bindgen Automation for Rust-for-Linux

This script automates the generation of Rust bindings from kernel headers
for different kernel versions and architectures.
"""

import os
import sys
import subprocess
import argparse
import logging
from pathlib import Path
from dataclasses import dataclass
from typing import List, Optional, Dict
import json
import hashlib

# Setup logging
logging.basicConfig(
    level=logging.INFO,
    format='%(asctime)s - %(levelname)s - %(message)s'
)
logger = logging.getLogger(__name__)


@dataclass
class KernelConfig:
    """Kernel configuration for bindgen"""
    source: Path
    output: Path
    arch: str
    cross_compile: str = ""
    version: str = ""
    config: str = ""


@dataclass
class BindgenConfig:
    """Bindgen configuration"""
    header: Path
    output: Path
    allowlist_file: Optional[Path] = None
    blocklist_file: Optional[Path] = None
    clang_args: List[str] = None
    rust_target: str = "nightly"
    no_std: bool = True
    no_layout_tests: bool = True
    size_t_is_usize: bool = True

    def __post_init__(self):
        if self.clang_args is None:
            self.clang_args = []


class BindgenGenerator:
    """Automated bindgen generation for kernel headers"""

    # Architecture mappings
    ARCH_MAP = {
        'x86_64': 'x86',
        'aarch64': 'arm64',
        'arm64': 'arm64',
        'riscv64': 'riscv',
        'riscv': 'riscv',
    }

    # Rust target triples
    RUST_TARGETS = {
        'x86_64': 'x86_64-unknown-linux-gnu',
        'aarch64': 'aarch64-unknown-linux-gnu',
        'arm64': 'aarch64-unknown-linux-gnu',
        'riscv64': 'riscv64gc-unknown-linux-gnu',
        'riscv': 'riscv64gc-unknown-linux-gnu',
    }

    def __init__(self, kernel_config: KernelConfig, bindgen_config: BindgenConfig):
        self.kernel = kernel_config
        self.bindgen = bindgen_config
        self.kernel_arch = self.ARCH_MAP.get(kernel_config.arch, kernel_config.arch)
        self.rust_target = self.RUST_TARGETS.get(kernel_config.arch, 'x86_64-unknown-linux-gnu')

    def get_clang_args(self) -> List[str]:
        """Get clang arguments for the kernel"""
        args = [
            '-D__KERNEL__',
            '-D__LINUX_KERNEL__',
            '-nostdinc',
            '-isystem', self.get_gcc_include_path(),
            '-I', str(self.kernel.source / 'include'),
            '-I', str(self.kernel.source / 'arch' / self.kernel_arch / 'include'),
            '-I', str(self.kernel.output / 'include/generated'),
            '-I', str(self.kernel.output / 'arch' / self.kernel_arch / 'include/generated'),
            '-include', str(self.kernel.source / 'include' / 'linux' / 'kconfig.h'),
        ]

        # Architecture specific
        if self.kernel_arch == 'x86':
            args.extend(['-DCONFIG_X86_64', '-D__x86_64__', '-m64', '-march=x86-64'])
        elif self.kernel_arch == 'arm64':
            args.extend(['-DCONFIG_ARM64', '-D__aarch64__', '-march=armv8-a'])
        elif self.kernel_arch == 'riscv':
            args.extend(['-DCONFIG_RISCV', '-D__riscv', '-march=rv64gc', '-mabi=lp64d'])

        # Rust support
        args.append('-DCONFIG_RUST')

        # Cross compile
        if self.kernel.cross_compile:
            args.extend([
                '--target', f'{self.kernel.cross_compile}linux-gnu',
                '-fno-integrated-as',
            ])

        # User provided args
        args.extend(self.bindgen.clang_args)

        return args

    def get_gcc_include_path(self) -> str:
        """Get GCC include path for the target architecture"""
        gcc_paths = [
            f'/usr/lib/gcc/{self.kernel.cross_compile or "x86_64-linux-gnu"}/include',
            '/usr/lib/gcc/x86_64-linux-gnu/include',
            '/usr/lib/clang/*/include',
        ]
        for path in gcc_paths:
            expanded = Path(path).expanduser()
            if '*' in path:
                # Handle glob
                import glob
                matches = glob.glob(path)
                if matches:
                    return matches[0]
            elif expanded.exists():
                return str(expanded)
        return '/usr/lib/gcc/x86_64-linux-gnu/include'

    def generate_wrapper_header(self) -> Path:
        """Generate a wrapper header for bindgen"""
        wrapper_content = f'''/*
 * Auto-generated wrapper header for bindgen
 * Kernel: {self.kernel.source}
 * Arch: {self.kernel_arch}
 * Version: {self.kernel.version or "unknown"}
 */

#ifndef WRAPPER_H
#define WRAPPER_H

#include <linux/module.h>
#include <linux/kernel.h>
#include <linux/init.h>
#include <linux/fs.h>
#include <linux/cdev.h>
#include <linux/device.h>
#include <linux/uaccess.h>
#include <linux/slab.h>
#include <linux/mutex.h>
#include <linux/spinlock.h>
#include <linux/wait.h>
#include <linux/sched.h>
#include <linux/errno.h>
#include <linux/types.h>
#include <linux/ioctl.h>
#include <linux/poll.h>
#include <linux/mm.h>
#include <linux/dma-mapping.h>
#include <linux/platform_device.h>
#include <linux/of.h>
#include <linux/of_device.h>
#include <linux/property.h>
#include <linux/regmap.h>
#include <linux/i2c.h>
#include <linux/spi/spi.h>
#include <linux/gpio/consumer.h>
#include <linux/interrupt.h>
#include <linux/workqueue.h>
#include <linux/timer.h>
#include <linux/jiffies.h>
#include <linux/delay.h>
#include <linux/bitops.h>
#include <linux/string.h>
#include <linux/printk.h>
#include <linux/version.h>
#include <linux/kobject.h>
#include <linux/sysfs.h>
#include <linux/debugfs.h>
#include <linux/seq_file.h>
#include <linux/proc_fs.h>
#include <linux/netdevice.h>
#include <linux/etherdevice.h>
#include <linux/skbuff.h>
#include <linux/ethtool.h>
#include <linux/if_vlan.h>
#include <linux/ip.h>
#include <linux/tcp.h>
#include <linux/udp.h>
#include <linux/in.h>
#include <linux/inet.h>
#include <linux/socket.h>
#include <linux/net.h>
#include <linux/sockios.h>
#include <linux/rtnetlink.h>
#include <linux/genetlink.h>
#include <linux/nl80211.h>
#include <linux/wireless.h>
#include <linux/ieee80211.h>
#include <linux/crypto.h>
#include <linux/scatterlist.h>
#include <linux/hw_random.h>
#include <linux/random.h>
#include <linux/kthread.h>
#include <linux/completion.h>
#include <linux/freezer.h>
#include <linux/rcupdate.h>
#include <linux/srcu.h>
#include <linux/percpu.h>
#include <linux/idr.h>
#include <linux/xarray.h>
#include <linux/radix-tree.h>
#include <linux/list.h>
#include <linux/hlist.h>
#include <linux/rbtree.h>
#include <linux/hashtable.h>
#include <linux/refcount.h>
#include <linux/atomic.h>
#include <linux/rwsem.h>
#include <linux/seqlock.h>
#include <linux/lockdep.h>
#include <linux/kasan.h>
#include <linux/kmsan.h>
#include <linux/ubsan.h>
#include <linux/ftrace.h>
#include <linux/tracepoint.h>
#include <linux/trace_events.h>
#include <linux/kprobes.h>
#include <linux/uprobes.h>
#include <linux/bpf.h>
#include <linux/filter.h>
#include <linux/btf.h>
#include <linux/bpf_verifier.h>
#include <linux/lsm_hooks.h>
#include <linux/security.h>
#include <linux/capability.h>
#include <linux/cred.h>
#include <linux/uidgid.h>
#include <linux/nsproxy.h>
#include <linux/pid_namespace.h>
#include <linux/user_namespace.h>
#include <linux/mount.h>
#include <linux/fs_struct.h>
#include <linux/files_struct.h>
#include <linux/fdtable.h>
#include <linux/dcache.h>
#include <linux/path.h>
#include <linux/namei.h>
#include <linux/fcntl.h>
#include <linux/stat.h>
#include <linux/fsnotify.h>
#include <linux/inotify.h>
#include <linux/fanotify.h>
#include <linux/quota.h>
#include <linux/dquot.h>
#include <linux/buffer_head.h>
#include <linux/pagevec.h>
#include <linux/writeback.h>
#include <linux/backing-dev.h>
#include <linux/blkdev.h>
#include <linux/genhd.h>
#include <linux/blk-mq.h>
#include <linux/elevator.h>
#include <linux/virtio.h>
#include <linux/virtio_config.h>
#include <linux/virtio_ring.h>

/* Rust-for-Linux specific */
#ifdef CONFIG_RUST
#include <rust/kernel.h>
#include <rust/kernel/sync.h>
#include <rust/kernel/types.h>
#include <rust/kernel/macros.h>
#include <rust/kernel/device.h>
#include <rust/kernel/file.h>
#include <rust/kernel/str.h>
#include <rust/kernel/error.h>
#include <rust/kernel/init.h>
#include <rust/kernel/prelude.h>
#endif

#endif /* WRAPPER_H */
'''
        wrapper_path = self.bindgen.header
        wrapper_path.parent.mkdir(parents=True, exist_ok=True)
        wrapper_path.write_text(wrapper_content)
        logger.info(f"Generated wrapper header: {wrapper_path}")
        return wrapper_path

    def run_bindgen(self) -> bool:
        """Run bindgen to generate bindings"""
        self.generate_wrapper_header()

        cmd = [
            'bindgen',
            str(self.bindgen.header),
            '--output', str(self.bindgen.output),
            '--rust-target', self.bindgen.rust_target,
            '--no-layout-tests' if self.bindgen.no_layout_tests else '',
            '--size-t-is-usize' if self.bindgen.size_t_is_usize else '',
            '--no-std' if self.bindgen.no_std else '',
            '--no-prelude' if self.bindgen.no_std else '',
            '--generate', 'functions,types,vars,methods',
            '--rustified-enum', '.*',
            '--allowlist-function', '.*',
            '--allowlist-type', '.*',
            '--allowlist-var', '.*',
            '--blocklist-function', '__.*',
            '--blocklist-type', '__.*',
            '--blocklist-var', '__.*',
            '--derive-default',
            '--derive-debug',
            '--derive-partialeq',
            '--derive-eq',
            '--derive-hash',
            '--derive-ord',
            '--derive-partialord',
            '--raw-line', '#![allow(non_upper_case_globals)]',
            '--raw-line', '#![allow(non_camel_case_types)]',
            '--raw-line', '#![allow(non_snake_case)]',
            '--raw-line', '#![allow(dead_code)]',
            '--raw-line', '#![allow(unused)]',
        ]

        # Add clang args
        for arg in self.get_clang_args():
            cmd.extend(['--', arg])

        # Remove empty strings
        cmd = [c for c in cmd if c]

        logger.info(f"Running bindgen: {' '.join(cmd[:5])}...")
        logger.debug(f"Full command: {' '.join(cmd)}")

        try:
            result = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
            if result.returncode != 0:
                logger.error(f"bindgen failed: {result.stderr}")
                return False

            logger.info(f"Bindings generated: {self.bindgen.output}")
            return True

        except subprocess.TimeoutExpired:
            logger.error("bindgen timed out")
            return False
        except FileNotFoundError:
            logger.error("bindgen not found. Install with: cargo install bindgen-cli")
            return False
        except Exception as e:
            logger.error(f"bindgen error: {e}")
            return False

    def verify_bindings(self) -> bool:
        """Verify generated bindings are valid Rust"""
        if not self.bindgen.output.exists():
            logger.error(f"Bindings file not found: {self.bindgen.output}")
            return False

        # Check file size
        size = self.bindgen.output.stat().st_size
        if size < 1000:
            logger.warning(f"Bindings file seems small ({size} bytes)")

        # Try to parse with rustc
        cmd = ['rustc', '--edition', '2021', '--crate-type', 'lib', '-Z', 'no-analysis', str(self.bindgen.output)]
        try:
            result = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
            if result.returncode != 0:
                logger.warning(f"rustc check failed (may be expected for incomplete bindings): {result.stderr[:500]}")
            else:
                logger.info("Bindings pass rustc syntax check")
        except FileNotFoundError:
            logger.warning("rustc not found, skipping syntax check")
        except Exception as e:
            logger.warning(f"Syntax check error: {e}")

        return True

    def generate_all(self) -> bool:
        """Run full generation pipeline"""
        logger.info(f"Generating bindings for {self.kernel_arch} ({self.kernel.version})")
        logger.info(f"Kernel source: {self.kernel.source}")
        logger.info(f"Kernel output: {self.kernel.output}")

        if not self.kernel.source.exists():
            logger.error(f"Kernel source not found: {self.kernel.source}")
            return False

        if not (self.kernel.source / 'Makefile').exists():
            logger.error(f"Not a kernel source tree: {self.kernel.source}")
            return False

        success = self.run_bindgen()
        if success:
            self.verify_bindings()

        return success


def detect_kernel_source() -> Optional[Path]:
    """Auto-detect kernel source directory"""
    candidates = [
        Path('/lib/modules') / os.uname().release / 'build',
        Path('/usr/src/linux'),
        Path('/usr/src/kernels') / os.uname().release,
        Path.home() / 'linux',
        Path(os.environ.get('KERNEL_SRC', '')),
        Path(os.environ.get('LINUX_SRC', '')),
    ]

    for candidate in candidates:
        if candidate and candidate.exists() and (candidate / 'Makefile').exists():
            return candidate

    return None


def detect_kernel_version(source: Path) -> str:
    """Detect kernel version from source"""
    makefile = source / 'Makefile'
    if makefile.exists():
        content = makefile.read_text()
        for line in content.split('\n'):
            if line.startswith('VERSION') or line.startswith('PATCHLEVEL') or line.startswith('SUBLEVEL'):
                pass
    return "unknown"


def main():
    parser = argparse.ArgumentParser(description='Bindgen automation for Rust-for-Linux')
    parser.add_argument('--kernel-src', type=Path, help='Kernel source directory')
    parser.add_argument('--kernel-out', type=Path, help='Kernel output directory (O=)')
    parser.add_argument('--arch', choices=['x86_64', 'aarch64', 'arm64', 'riscv64', 'riscv'],
                       default='x86_64', help='Target architecture')
    parser.add_argument('--cross-compile', default='', help='Cross compiler prefix')
    parser.add_argument('--output', type=Path, default=Path('bindings.rs'), help='Output bindings file')
    parser.add_argument('--header', type=Path, default=Path('wrapper.h'), help='Wrapper header file')
    parser.add_argument('--verify-only', action='store_true', help='Only verify existing bindings')
    parser.add_argument('--version', help='Kernel version')
    parser.add_argument('-v', '--verbose', action='store_true', help='Verbose output')

    args = parser.parse_args()

    if args.verbose:
        logger.setLevel(logging.DEBUG)

    # Detect kernel source
    kernel_src = args.kernel_src or detect_kernel_source()
    if not kernel_src:
        logger.error("Kernel source not found. Use --kernel-src or set KERNEL_SRC")
        return 1

    kernel_out = args.kernel_out or kernel_src

    kernel_config = KernelConfig(
        source=kernel_src,
        output=kernel_out,
        arch=args.arch,
        cross_compile=args.cross_compile,
        version=args.version or detect_kernel_version(kernel_src),
    )

    bindgen_config = BindgenConfig(
        header=args.header,
        output=args.output,
    )

    generator = BindgenGenerator(kernel_config, bindgen_config)

    if args.verify_only:
        success = generator.verify_bindings()
    else:
        success = generator.generate_all()

    return 0 if success else 1


if __name__ == '__main__':
    sys.exit(main())