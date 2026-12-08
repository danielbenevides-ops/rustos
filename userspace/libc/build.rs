use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let target = env::var("TARGET").unwrap();
    let host = env::var("HOST").unwrap();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());

    // Check if we should use system musl
    if env::var("CARGO_FEATURE_SYSTEM_MUSL").is_ok() {
        println!("cargo:rustc-link-lib=musl");
        println!("cargo:rerun-if-env-changed=CARGO_FEATURE_SYSTEM_MUSL");
        return;
    }

    // Build musl from source for the target
    let musl_dir = manifest_dir.join("musl-src");
    let install_dir = out_dir.join("musl-install");

    // Download and extract musl if not present
    if !musl_dir.exists() {
        download_and_extract_musl(&musl_dir);
    }

    // Configure and build musl
    build_musl(&musl_dir, &install_dir, &target);

    // Link against our built musl
    println!("cargo:rustc-link-search=native={}", install_dir.join("lib").display());
    println!("cargo:rustc-link-lib=static=c");
    println!("cargo:rustc-link-lib=static=crypt");
    println!("cargo:rustc-link-lib=static=dl");
    println!("cargo:rustc-link-lib=static=m");
    println!("cargo:rustc-link-lib=static=pthread");
    println!("cargo:rustc-link-lib=static=resolv");
    println!("cargo:rustc-link-lib=static=rt");
    println!("cargo:rustc-link-lib=static=util");
    println!("cargo:rustc-link-lib=static=xnet");

    // Include path for musl headers
    println!("cargo:include={}", install_dir.join("include").display());

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=musl-src/");
}

fn download_and_extract_musl(dest: &PathBuf) {
    let version = "1.2.5";
    let url = format!("https://musl.libc.org/releases/musl-{}.tar.gz", version);
    let tarball = dest.parent().unwrap().join(format!("musl-{}.tar.gz", version));

    println!("Downloading musl {} from {}", version, url);

    // Download using curl or wget
    let status = Command::new("curl")
        .args(["-L", "-o", tarball.to_str().unwrap(), &url])
        .status()
        .expect("Failed to download musl. Please install curl or wget.");

    if !status.success() {
        // Try wget
        let status = Command::new("wget")
            .args(["-O", tarball.to_str().unwrap(), &url])
            .status()
            .expect("Failed to download musl with wget");
        if !status.success() {
            panic!("Failed to download musl");
        }
    }

    // Extract
    let status = Command::new("tar")
        .args(["-xzf", tarball.to_str().unwrap(), "-C", dest.parent().unwrap().to_str().unwrap()])
        .status()
        .expect("Failed to extract musl");

    if !status.success() {
        panic!("Failed to extract musl");
    }

    // Rename to musl-src
    let extracted = dest.parent().unwrap().join(format!("musl-{}", version));
    std::fs::rename(&extracted, dest).expect("Failed to rename musl directory");

    // Clean up tarball
    std::fs::remove_file(&tarball).ok();
}

fn build_musl(src_dir: &PathBuf, install_dir: &PathBuf, target: &str) {
    // Determine target triplet for musl
    let musl_target = match target {
        t if t.contains("x86_64") && t.contains("linux") => "x86_64-linux-musl",
        t if t.contains("aarch64") && t.contains("linux") => "aarch64-linux-musl",
        t if t.contains("riscv64") && t.contains("linux") => "riscv64-linux-musl",
        t if t.contains("i686") && t.contains("linux") => "i386-linux-musl",
        t if t.contains("arm") && t.contains("linux") => "arm-linux-musleabihf",
        _ => {
            println!("cargo:warning=Unknown target {}, using default x86_64-linux-musl", target);
            "x86_64-linux-musl"
        }
    };

    // Create install directory
    std::fs::create_dir_all(install_dir).expect("Failed to create install directory");

    // Configure musl
    let mut configure = Command::new("./configure");
    configure
        .current_dir(src_dir)
        .arg(format!("--prefix={}", install_dir.display()))
        .arg(format!("--target={}", musl_target))
        .arg("--disable-shared")
        .arg("--enable-static")
        .arg("--enable-optimize=size")
        .arg("--disable-debug");

    // Add cross-compilation flags if needed
    if target != env::var("HOST").unwrap() {
        configure.arg("--host").arg(musl_target);
    }

    println!("Configuring musl for {}", musl_target);
    let status = configure.status().expect("Failed to run musl configure");
    if !status.success() {
        panic!("musl configure failed");
    }

    // Build musl
    let mut make = Command::new("make");
    make.current_dir(src_dir)
        .arg("-j")
        .arg(std::thread::available_parallelism().map(|n| n.get().to_string()).unwrap_or("4".to_string()));

    println!("Building musl...");
    let status = make.status().expect("Failed to run make");
    if !status.success() {
        panic!("musl build failed");
    }

    // Install musl
    let mut make_install = Command::new("make");
    make_install.current_dir(src_dir).arg("install");

    println!("Installing musl...");
    let status = make_install.status().expect("Failed to run make install");
    if !status.success() {
        panic!("musl install failed");
    }

    println!("musl built and installed to {}", install_dir.display());
}