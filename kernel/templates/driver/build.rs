//! Build script for Rust kernel driver template
//!
//! This build script handles:
//! - Kernel header detection
//! - Bindgen generation for kernel APIs
//! - Compilation flags for kernel module building

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=KERNEL_SRC");
    println!("cargo:rerun-if-env-changed=KERNEL_OUT");
    println!("cargo:rerun-if-env-changed=ARCH");
    println!("cargo:rerun-if-env-changed=CROSS_COMPILE");

    let kernel_src = get_kernel_source();
    let kernel_out = get_kernel_output(&kernel_src);
    let arch = get_arch();
    let cross_compile = get_cross_compile();

    setup_kernel_env(&kernel_src, &kernel_out, &arch, &cross_compile);
    generate_bindings(&kernel_src, &kernel_out, &arch);
    setup_compiler_flags(&kernel_src, &kernel_out, &arch, &cross_compile);
    setup_linker_script();
}

fn get_kernel_source() -> PathBuf {
    if let Ok(src) = env::var("KERNEL_SRC") {
        PathBuf::from(src)
    } else if let Ok(src) = env::var("LINUX_SRC") {
        PathBuf::from(src)
    } else {
        // Try common locations
        let candidates = [
            "/lib/modules/$(uname -r)/build",
            "/usr/src/linux",
            "/usr/src/kernels/$(uname -r)",
            "/home/$(whoami)/linux",
        ];

        for candidate in candidates {
            let expanded = shellexpand::tilde(candidate).to_string();
            let path = PathBuf::from(&expanded);
            if path.join("Makefile").exists() && path.join("Kconfig").exists() {
                return path;
            }
        }

        panic!(
            "Kernel source not found. Set KERNEL_SRC or LINUX_SRC environment variable.\n\
             Tried: {:?}",
            candidates
        );
    }
}

fn get_kernel_output(kernel_src: &Path) -> PathBuf {
    if let Ok(out) = env::var("KERNEL_OUT") {
        PathBuf::from(out)
    } else if let Ok(out) = env::var("O") {
        kernel_src.join(out)
    } else {
        kernel_src.to_path_buf()
    }
}

fn get_arch() -> String {
    env::var("ARCH").unwrap_or_else(|_| {
        // Detect from target
        let target = env::var("TARGET").unwrap_or_default();
        if target.contains("aarch64") {
            "arm64".to_string()
        } else if target.contains("riscv64") {
            "riscv".to_string()
        } else {
            "x86_64".to_string()
        }
    })
}

fn get_cross_compile() -> String {
    env::var("CROSS_COMPILE").unwrap_or_default()
}

fn setup_kernel_env(
    kernel_src: &Path,
    kernel_out: &Path,
    arch: &str,
    cross_compile: &str,
) {
    println!("cargo:rustc-env=KERNEL_SRC={}", kernel_src.display());
    println!("cargo:rustc-env=KERNEL_OUT={}", kernel_out.display());
    println!("cargo:rustc-env=ARCH={}", arch);
    println!("cargo:rustc-env=CROSS_COMPILE={}", cross_compile);

    // Add kernel include paths
    println!("cargo:include={}/include", kernel_src.display());
    println!("cargo:include={}/arch/{}/include", kernel_src.display(), arch);
    println!("cargo:include={}/include/generated", kernel_out.display());
    println!("cargo:include={}/arch/{}/include/generated", kernel_out.display(), arch);

    // Rust-for-Linux specific paths
    println!("cargo:include={}/rust", kernel_src.display());
    println!("cargo:include={}/rust/kernel", kernel_src.display());
    println!("cargo:include={}/rust/kernel/sync", kernel_src.display());
    println!("cargo:include={}/rust/kernel/types", kernel_src.display());
}

fn generate_bindings(kernel_src: &Path, kernel_out: &Path, arch: &str) {
    let bindings_dir = PathBuf::from("bindings");
    std::fs::create_dir_all(&bindings_dir).ok();

    let mut builder = bindgen::Builder::default()
        .header("wrapper.h")
        .clang_arg(format!("-I{}/include", kernel_src.display()))
        .clang_arg(format!("-I{}/arch/{}/include", kernel_src.display(), arch))
        .clang_arg(format!("-I{}/include/generated", kernel_out.display()))
        .clang_arg(format!("-I{}/arch/{}/include/generated", kernel_out.display(), arch))
        .clang_arg("-D__KERNEL__")
        .clang_arg("-D__LINUX_KERNEL__")
        .clang_arg("-nostdinc")
        .clang_arg("-isystem")
        .clang_arg(format!("/usr/lib/gcc/{}/include", get_gcc_target(arch)))
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .allowlist_function(".*")
        .allowlist_type(".*")
        .allowlist_var(".*")
        .blocklist_type("__.*")
        .blocklist_function("__.*")
        .blocklist_var("__.*")
        .rustified_enum(".*")
        .generate_comments(true)
        .layout_tests(false)
        .size_t_is_usize(true);

    // Add architecture-specific defines
    match arch {
        "x86_64" => {
            builder = builder
                .clang_arg("-DCONFIG_X86_64")
                .clang_arg("-D__x86_64__");
        }
        "arm64" => {
            builder = builder
                .clang_arg("-DCONFIG_ARM64")
                .clang_arg("-D__aarch64__");
        }
        "riscv" => {
            builder = builder
                .clang_arg("-DCONFIG_RISCV")
                .clang_arg("-D__riscv");
        }
        _ => {}
    }

    let bindings = builder.generate().expect("Unable to generate bindings");

    let out_path = bindings_dir.join("bindings.rs");
    bindings
        .write_to_file(&out_path)
        .expect("Couldn't write bindings");

    println!("cargo:rerun-if-changed=wrapper.h");
    println!("cargo:rustc-link-search=native={}/lib", kernel_out.display());
}

fn setup_compiler_flags(kernel_src: &Path, kernel_out: &Path, arch: &str, cross_compile: &str) {
    let target = get_rust_target(arch);

    // Kernel compilation flags
    let cflags = get_kernel_cflags(kernel_src, kernel_out, arch);

    println!("cargo:rustc-link-arg=-nostdlib");
    println!("cargo:rustc-link-arg=-Tkernel.ld");
    println!("cargo:rustc-link-arg=-z");
    println!("cargo:rustc-link-arg=max-page-size=4096");
    println!("cargo:rustc-link-arg=-z");
    println!("cargo:rustc-link-arg=common-page-size=4096");

    for flag in cflags {
        println!("cargo:rustc-cfg=kernel_cflag=\"{}\"", flag);
    }

    // Set target
    println!("cargo:rustc-cfg=target_arch=\"{}\"", arch);
    println!("cargo:rustc-cfg=target_os=\"linux\"");
    println!("cargo:rustc-cfg=kernel_module");
}

fn get_kernel_cflags(kernel_src: &Path, kernel_out: &Path, arch: &str) -> Vec<String> {
    let mut flags = vec![
        "-nostdinc".to_string(),
        "-isystem".to_string(),
        format!("/usr/lib/gcc/{}/include", get_gcc_target(arch)),
        "-I".to_string() + &format!("{}/include", kernel_src.display()),
        "-I".to_string() + &format!("{}/arch/{}/include", kernel_src.display(), arch),
        "-I".to_string() + &format!("{}/include/generated", kernel_out.display()),
        "-I".to_string() + &format!("{}/arch/{}/include/generated", kernel_out.display(), arch),
        "-include".to_string() + &format!("{}/include/linux/kconfig.h", kernel_src.display()),
        "-D__KERNEL__".to_string(),
        "-D__LINUX_KERNEL__".to_string(),
        "-fno-pie".to_string(),
        "-fno-pic".to_string(),
        "-fno-stack-protector".to_string(),
        "-mno-sse".to_string(),
        "-mno-mmx".to_string(),
        "-mno-3dnow".to_string(),
        "-mno-avx".to_string(),
        "-fno-asynchronous-unwind-tables".to_string(),
        "-fno-unwind-tables".to_string(),
        "-fno-delete-null-pointer-checks".to_string(),
        "-fno-strict-overflow".to_string(),
        "-fno-strict-aliasing".to_string(),
        "-fwrapv".to_string(),
        "-fno-common".to_string(),
        "-fconserve-stack".to_string(),
        "-Werror=implicit-int".to_string(),
        "-Werror=implicit-function-declaration".to_string(),
        "-Werror=return-type".to_string(),
        "-Werror=format".to_string(),
        "-Werror=incompatible-pointer-types".to_string(),
        "-Werror=pointer-sign".to_string(),
        "-Wno-pointer-sign".to_string(),
        "-Wno-format-security".to_string(),
    ];

    match arch {
        "x86_64" => {
            flags.extend([
                "-m64".to_string(),
                "-march=x86-64".to_string(),
                "-mtune=generic".to_string(),
                "-DCONFIG_X86_64".to_string(),
                "-D__x86_64__".to_string(),
            ]);
        }
        "arm64" => {
            flags.extend([
                "-march=armv8-a".to_string(),
                "-DCONFIG_ARM64".to_string(),
                "-D__aarch64__".to_string(),
            ]);
        }
        "riscv" => {
            flags.extend([
                "-march=rv64gc".to_string(),
                "-mabi=lp64d".to_string(),
                "-DCONFIG_RISCV".to_string(),
                "-D__riscv".to_string(),
            ]);
        }
        _ => {}
    }

    flags
}

fn get_gcc_target(arch: &str) -> String {
    match arch {
        "x86_64" => "x86_64-linux-gnu".to_string(),
        "arm64" => "aarch64-linux-gnu".to_string(),
        "riscv" => "riscv64-linux-gnu".to_string(),
        _ => "x86_64-linux-gnu".to_string(),
    }
}

fn get_rust_target(arch: &str) -> String {
    match arch {
        "x86_64" => "x86_64-unknown-linux-gnu".to_string(),
        "arm64" => "aarch64-unknown-linux-gnu".to_string(),
        "riscv" => "riscv64gc-unknown-linux-gnu".to_string(),
        _ => "x86_64-unknown-linux-gnu".to_string(),
    }
}

fn setup_linker_script() {
    let linker_script = r#"
/*
 * Kernel module linker script for Rust modules
 * Based on the Linux kernel's module.lds
 */

SECTIONS
{
    /* Read-only sections */
    .text : {
        *(.text.*)
        *(.text)
        *(.rodata.*)
        *(.rodata)
        *(.rodata.str.*)
        __start_rodata = .;
        __stop_rodata = .;
    }

    /* Read-write data sections */
    .data : {
        *(.data.*)
        *(.data)
        *(.bss.*)
        *(.bss)
        *(COMMON)
        __start_data = .;
        __stop_data = .;
    }

    /* Kernel module specific sections */
    .modinfo : {
        __start_modinfo = .;
        *(.modinfo)
        __stop_modinfo = .;
    }

    .gnu.linkonce.this_module : {
        __start_this_module = .;
        *(.gnu.linkonce.this_module)
        __stop_this_module = .;
    }

    /* Exception handling */
    .eh_frame : {
        *(.eh_frame)
    }

    /* Debug info */
    .debug_info : { *(.debug_info) }
    .debug_abbrev : { *(.debug_abbrev) }
    .debug_line : { *(.debug_line) }
    .debug_frame : { *(.debug_frame) }
    .debug_str : { *(.debug_str) }
    .debug_loc : { *(.debug_loc) }
    .debug_ranges : { *(.debug_ranges) }

    /DISCARD/ : {
        *(.comment)
        *(.note.*)
        *(.eh_frame_hdr)
        *(.gnu.hash)
        *(.dynsym)
        *(.dynstr)
        *(.hash)
        *(.interp)
        *(.gnu.version*)
    }
}
"#;

    std::fs::write("kernel.ld", linker_script).expect("Failed to write linker script");
    println!("cargo:rerun-if-changed=build.rs");
}