//! Bindgen build script for Rust-for-Linux kernel modules
//!
//! This script generates Rust bindings from kernel headers using bindgen.
//! It's run as a build dependency for each crate.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::fs;

fn main() {
    // Get kernel build directory
    let kdir = env::var("KDIR").unwrap_or_else(|_| {
        format!("/lib/modules/{}/build", kernel_release())
    });

    let kernel_headers = Path::new(&kdir).join("include");
    let uapi_headers = Path::new(&kdir).join("include/uapi");

    // Determine which crate we're building for
    let crate_name = env::var("CARGO_PKG_NAME").unwrap_or_default();
    let out_dir = env::var("OUT_DIR").unwrap();
    let out_path = Path::new(&out_dir);

    println!("cargo:rerun-if-env-changed=KDIR");
    println!("cargo:rerun-if-changed={}", kernel_headers.display());
    println!("cargo:rerun-if-changed={}", uapi_headers.display());

    // Generate bindings based on crate
    match crate_name.as_str() {
        "rust_driver" => generate_driver_bindings(&kernel_headers, &uapi_headers, out_path),
        "rust_fs" => generate_fs_bindings(&kernel_headers, &uapi_headers, out_path),
        "rust_net" => generate_net_bindings(&kernel_headers, &uapi_headers, out_path),
        "rust_char" => generate_char_bindings(&kernel_headers, &uapi_headers, out_path),
        _ => {
            println!("cargo:warning=Unknown crate: {}, skipping bindgen", crate_name);
        }
    }
}

fn kernel_release() -> String {
    Command::new("uname")
        .arg("-r")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string())
}

fn generate_driver_bindings(kernel_headers: &Path, uapi_headers: &Path, out_path: &Path) {
    let bindings = bindgen::Builder::default()
        .header("wrapper.h")
        .clang_args(&[
            "-I", kernel_headers.to_str().unwrap(),
            "-I", uapi_headers.to_str().unwrap(),
            "-D__KERNEL__",
            "-DMODULE",
            "-DCONFIG_MODULES",
            "-DCONFIG_MODVERSIONS",
            "-include", "linux/kconfig.h",
        ])
        .rust_target(bindgen::RustTarget::Nightly)
        .ctypes_prefix("kernel::ffi::c_types")
        .derive_debug(true)
        .derive_default(true)
        .no_layout_tests(true)
        .generate_block(true)
        .blocklist_type("IPV6_FLOWLABEL_MGR")
        .blocklist_type("FPU")
        .blocklist_function(".*_init$")
        .blocklist_function(".*_exit$")
        .blocklist_var(".*_init$")
        .blocklist_var(".*_exit$")
        .allowlist_file("linux/module.h")
        .allowlist_file("linux/kernel.h")
        .allowlist_file("linux/init.h")
        .allowlist_file("linux/slab.h")
        .allowlist_file("linux/fs.h")
        .allowlist_file("linux/cdev.h")
        .allowlist_file("linux/device.h")
        .allowlist_file("linux/pci.h")
        .allowlist_file("linux/platform_device.h")
        .allowlist_file("linux/interrupt.h")
        .allowlist_file("linux/dma-mapping.h")
        .allowlist_file("linux/io.h")
        .allowlist_file("linux/mm.h")
        .allowlist_file("linux/vmalloc.h")
        .allowlist_file("linux/bitops.h")
        .allowlist_file("linux/string.h")
        .allowlist_file("linux/errno.h")
        .allowlist_file("linux/types.h")
        .allowlist_file("linux/compiler.h")
        .allowlist_file("linux/printk.h")
        .allowlist_file("linux/spinlock.h")
        .allowlist_file("linux/mutex.h")
        .allowlist_file("linux/wait.h")
        .allowlist_file("linux/workqueue.h")
        .allowlist_file("linux/timer.h")
        .allowlist_file("linux/jiffies.h")
        .allowlist_file("linux/delay.h")
        .allowlist_file("linux/kthread.h")
        .allowlist_file("linux/completion.h")
        .allowlist_file("linux/atomic.h")
        .allowlist_file("linux/refcount.h")
        .allowlist_file("linux/rcupdate.h")
        .allowlist_file("linux/list.h")
        .allowlist_file("linux/rbtree.h")
        .allowlist_file("linux/hashtable.h")
        .allowlist_file("linux/idr.h")
        .allowlist_file("linux/xarray.h")
        .allowlist_file("linux/percpu.h")
        .allowlist_file("linux/cpumask.h")
        .allowlist_file("linux/smp.h")
        .allowlist_file("linux/preempt.h")
        .allowlist_file("linux/sched.h")
        .allowlist_file("linux/cred.h")
        .allowlist_file("linux/capability.h")
        .allowlist_file("linux/security.h")
        .allowlist_file("linux/lsm_hooks.h")
        .allowlist_file("linux/kobject.h")
        .allowlist_file("linux/sysfs.h")
        .allowlist_file("linux/kref.h")
        .allowlist_file("linux/property.h")
        .allowlist_file("linux/of.h")
        .allowlist_file("linux/of_device.h")
        .allowlist_file("linux/of_platform.h")
        .allowlist_file("linux/acpi.h")
        .allowlist_file("linux/firmware.h")
        .allowlist_file("linux/regulator.h")
        .allowlist_file("linux/clk.h")
        .allowlist_file("linux/reset.h")
        .allowlist_file("linux/pinctrl.h")
        .allowlist_file("linux/gpio.h")
        .allowlist_file("linux/irq.h")
        .allowlist_file("linux/irqdomain.h")
        .allowlist_file("linux/msi.h")
        .allowlist_file("linux/dmaengine.h")
        .allowlist_file("linux/dma-buf.h")
        .allowlist_file("linux/dma-heap.h")
        .allowlist_file("linux/videodev2.h")
        .allowlist_file("linux/media-bus-format.h")
        .allowlist_file("linux/i2c.h")
        .allowlist_file("linux/spi.h")
        .allowlist_file("linux/mtd.h")
        .allowlist_file("linux/nvmem.h")
        .allowlist_file("linux/hwmon.h")
        .allowlist_file("linux/thermal.h")
        .allowlist_file("linux/pwm.h")
        .allowlist_file("linux/leds.h")
        .allowlist_file("linux/input.h")
        .allowlist_file("linux/hid.h")
        .allowlist_file("linux/usb.h")
        .allowlist_file("linux/usb/ch9.h")
        .allowlist_file("linux/mmc/host.h")
        .allowlist_file("linux/mmc/card.h")
        .allowlist_file("linux/mmc/sdio.h")
        .allowlist_file("linux/mmc/sd.h")
        .allowlist_file("linux/scsi.h")
        .allowlist_file("linux/scsi/scsi_host.h")
        .allowlist_file("linux/blkdev.h")
        .allowlist_file("linux/blk-mq.h")
        .allowlist_file("linux/elevator.h")
        .allowlist_file("linux/genhd.h")
        .allowlist_file("linux/hdreg.h")
        .allowlist_file("linux/ata.h")
        .allowlist_file("linux/libata.h")
        .allowlist_file("linux/nvme.h")
        .generate()
        .expect("Unable to generate driver bindings");

    let out_file = out_path.join("bindings.rs");
    bindings.write_to_file(&out_file).expect("Couldn't write driver bindings");
    println!("cargo:rustc-env=DRIVER_BINDINGS={}", out_file.display());
}

fn generate_fs_bindings(kernel_headers: &Path, uapi_headers: &Path, out_path: &Path) {
    let bindings = bindgen::Builder::default()
        .header("wrapper.h")
        .clang_args(&[
            "-I", kernel_headers.to_str().unwrap(),
            "-I", uapi_headers.to_str().unwrap(),
            "-D__KERNEL__",
            "-DMODULE",
        ])
        .rust_target(bindgen::RustTarget::Nightly)
        .ctypes_prefix("kernel::ffi::c_types")
        .derive_debug(true)
        .derive_default(true)
        .no_layout_tests(true)
        .generate_block(true)
        .allowlist_file("linux/fs.h")
        .allowlist_file("linux/fs_struct.h")
        .allowlist_file("linux/fcntl.h")
        .allowlist_file("linux/file.h")
        .allowlist_file("linux/dcache.h")
        .allowlist_file("linux/inode.h")
        .allowlist_file("linux/mount.h")
        .allowlist_file("linux/namei.h")
        .allowlist_file("linux/namespace.h")
        .allowlist_file("linux/fsnotify.h")
        .allowlist_file("linux/quota.h")
        .allowlist_file("linux/buffer_head.h")
        .allowlist_file("linux/page-flags.h")
        .allowlist_file("linux/writeback.h")
        .allowlist_file("linux/mpage.h")
        .allowlist_file("linux/fs_context.h")
        .allowlist_file("linux/fscrypt.h")
        .allowlist_file("linux/fsverity.h")
        .allowlist_file("linux/fs_parser.h")
        .allowlist_file("linux/vfs.h")
        .allowlist_file("linux/seq_file.h")
        .allowlist_file("linux/poll.h")
        .allowlist_file("linux/aio.h")
        .allowlist_file("linux/falloc.h")
        .allowlist_file("linux/splice.h")
        .allowlist_file("linux/magic.h")
        .allowlist_file("linux/stat.h")
        .allowlist_file("linux/statfs.h")
        .allowlist_file("linux/fs_types.h")
        .allowlist_file("linux/bio.h")
        .allowlist_file("linux/blkdev.h")
        .allowlist_file("linux/blk_types.h")
        .allowlist_file("linux/blk-mq.h")
        .generate()
        .expect("Unable to generate fs bindings");

    let out_file = out_path.join("bindings.rs");
    bindings.write_to_file(&out_file).expect("Couldn't write fs bindings");
    println!("cargo:rustc-env=FS_BINDINGS={}", out_file.display());
}

fn generate_net_bindings(kernel_headers: &Path, uapi_headers: &Path, out_path: &Path) {
    let bindings = bindgen::Builder::default()
        .header("wrapper.h")
        .clang_args(&[
            "-I", kernel_headers.to_str().unwrap(),
            "-I", uapi_headers.to_str().unwrap(),
            "-D__KERNEL__",
            "-DMODULE",
        ])
        .rust_target(bindgen::RustTarget::Nightly)
        .ctypes_prefix("kernel::ffi::c_types")
        .derive_debug(true)
        .derive_default(true)
        .no_layout_tests(true)
        .generate_block(true)
        .allowlist_file("linux/netdevice.h")
        .allowlist_file("linux/etherdevice.h")
        .allowlist_file("linux/skbuff.h")
        .allowlist_file("linux/if_ether.h")
        .allowlist_file("linux/if_vlan.h")
        .allowlist_file("linux/if_bridge.h")
        .allowlist_file("linux/if_tunnel.h")
        .allowlist_file("linux/if_pppox.h")
        .allowlist_file("linux/ip.h")
        .allowlist_file("linux/tcp.h")
        .allowlist_file("linux/udp.h")
        .allowlist_file("linux/icmp.h")
        .allowlist_file("linux/igmp.h")
        .allowlist_file("linux/inet.h")
        .allowlist_file("linux/inetdevice.h")
        .allowlist_file("linux/route.h")
        .allowlist_file("linux/netfilter.h")
        .allowlist_file("linux/netfilter_ipv4.h")
        .allowlist_file("linux/netfilter_ipv6.h")
        .allowlist_file("linux/netfilter/nf_tables.h")
        .allowlist_file("linux/netfilter/nf_conntrack.h")
        .allowlist_file("linux/netfilter/nf_nat.h")
        .allowlist_file("linux/netfilter/x_tables.h")
        .allowlist_file("linux/ipv6.h")
        .allowlist_file("linux/ipv6_route.h")
        .allowlist_file("linux/ip6_fib.h")
        .allowlist_file("linux/tcp_ipv6.h")
        .allowlist_file("linux/udp_ipv6.h")
        .allowlist_file("linux/raw.h")
        .allowlist_file("linux/inet_diag.h")
        .allowlist_file("linux/tcp_diag.h")
        .allowlist_file("linux/udp_diag.h")
        .allowlist_file("linux/sockios.h")
        .allowlist_file("linux/socket.h")
        .allowlist_file("linux/net.h")
        .allowlist_file("linux/netlink.h")
        .allowlist_file("linux/rtnetlink.h")
        .allowlist_file("linux/genetlink.h")
        .allowlist_file("linux/pkt_sched.h")
        .allowlist_file("linux/pkt_cls.h")
        .allowlist_file("linux/tc_act.h")
        .allowlist_file("linux/tc_ematch.h")
        .allowlist_file("linux/flow_dissector.h")
        .allowlist_file("linux/flow_offload.h")
        .allowlist_file("linux/flow.h")
        .allowlist_file("linux/xdp.h")
        .allowlist_file("linux/bpf.h")
        .allowlist_file("linux/filter.h")
        .allowlist_file("linux/if_link.h")
        .generate()
        .expect("Unable to generate net bindings");

    let out_file = out_path.join("bindings.rs");
    bindings.write_to_file(&out_file).expect("Couldn't write net bindings");
    println!("cargo:rustc-env=NET_BINDINGS={}", out_file.display());
}

fn generate_char_bindings(kernel_headers: &Path, uapi_headers: &Path, out_path: &Path) {
    let bindings = bindgen::Builder::default()
        .header("wrapper.h")
        .clang_args(&[
            "-I", kernel_headers.to_str().unwrap(),
            "-I", uapi_headers.to_str().unwrap(),
            "-D__KERNEL__",
            "-DMODULE",
        ])
        .rust_target(bindgen::RustTarget::Nightly)
        .ctypes_prefix("kernel::ffi::c_types")
        .derive_debug(true)
        .derive_default(true)
        .no_layout_tests(true)
        .generate_block(true)
        .allowlist_file("linux/cdev.h")
        .allowlist_file("linux/device.h")
        .allowlist_file("linux/fs.h")
        .allowlist_file("linux/uaccess.h")
        .allowlist_file("linux/ioctl.h")
        .allowlist_file("linux/poll.h")
        .allowlist_file("linux/sched.h")
        .allowlist_file("linux/wait.h")
        .allowlist_file("linux/mutex.h")
        .allowlist_file("linux/spinlock.h")
        .allowlist_file("linux/slab.h")
        .allowlist_file("linux/kref.h")
        .allowlist_file("linux/idr.h")
        .allowlist_file("linux/errno.h")
        .allowlist_file("linux/types.h")
        .generate()
        .expect("Unable to generate char bindings");

    let out_file = out_path.join("bindings.rs");
    bindings.write_to_file(&out_file).expect("Couldn't write char bindings");
    println!("cargo:rustc-env=CHAR_BINDINGS={}", out_file.display());
}