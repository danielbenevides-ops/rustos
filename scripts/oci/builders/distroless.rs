#!/usr/bin/env rust
//! Distroless Image Builder
//! Creates minimal images with musl + busybox + app only

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistrolessOptions {
    pub app_binary: PathBuf,
    pub app_name: String,
    pub version: String,
    pub base: DistrolessBase,
    pub include_ca_certs: bool,
    pub include_tzdata: bool,
    pub include_ssl: bool,
    pub user: String,
    pub uid: u32,
    pub gid: u32,
    pub env: HashMap<String, String>,
    pub entrypoint: Vec<String>,
    pub cmd: Vec<String>,
    pub exposed_ports: Vec<u16>,
    pub volumes: Vec<String>,
    pub labels: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DistrolessBase {
    Scratch,
    BusyboxMusl,
    GcrDistroless,
    Custom(String),
}

pub struct DistrolessBuilder {
    cache_dir: PathBuf,
}

impl DistrolessBuilder {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self { cache_dir }
    }

    pub fn build(&self, options: DistrolessOptions) -> Result<DistrolessResult> {
        let build_dir = self.cache_dir.join("distroless").join(&options.app_name);
        std::fs::create_dir_all(&build_dir)?;

        self.prepare_rootfs(&build_dir, &options)?;
        self.copy_application(&build_dir, &options)?;
        self.create_dockerfile(&build_dir, &options)?;
        self.build_image(&build_dir, &options)?;

        let image_tag = format!("{}:{}", options.app_name, options.version);
        let digest = self.get_image_digest(&image_tag)?;
        let size = self.get_image_size(&image_tag)?;

        Ok(DistrolessResult {
            image_tag,
            digest,
            size,
            layers: self.count_layers(&image_tag)?,
        })
    }

    fn prepare_rootfs(&self, build_dir: &Path, options: &DistrolessOptions) -> Result<()> {
        let rootfs = build_dir.join("rootfs");
        std::fs::create_dir_all(&rootfs)?;

        match options.base {
            DistrolessBase::Scratch => {
                // Nothing to copy, we'll copy individual files
            }
            DistrolessBase::BusyboxMusl => {
                self.extract_busybox_musl(&rootfs)?;
            }
            DistrolessBase::GcrDistroless => {
                self.extract_gcr_distroless(&rootfs)?;
            }
            DistrolessBase::Custom(ref image) => {
                self.extract_custom_base(&rootfs, image)?;
            }
        }

        if options.include_ca_certs {
            self.copy_ca_certs(&rootfs)?;
        }

        if options.include_tzdata {
            self.copy_tzdata(&rootfs)?;
        }

        if options.include_ssl {
            self.copy_ssl_libs(&rootfs)?;
        }

        self.setup_user(&rootfs, &options)?;
        self.setup_directories(&rootfs, &options)?;

        Ok(())
    }

    fn extract_busybox_musl(&self, rootfs: &Path) -> Result<()> {
        let mut cmd = Command::new("docker");
        cmd.args(["create", "--name", "busybox-extract", "busybox:musl"]);
        cmd.output()?;

        let dirs = ["/bin", "/sbin", "/usr/bin", "/usr/sbin", "/lib", "/usr/lib", "/etc"];
        for dir in &dirs {
            let mut cmd = Command::new("docker");
            cmd.args(["cp", &format!("busybox-extract:{}", dir), rootfs.to_str().unwrap()]);
            cmd.output()?;
        }

        Command::new("docker").args(["rm", "-f", "busybox-extract"]).output()?;
        Ok(())
    }

    fn extract_gcr_distroless(&self, rootfs: &Path) -> Result<()> {
        let mut cmd = Command::new("docker");
        cmd.args(["create", "--name", "distroless-extract", "gcr.io/distroless/static:latest"]);
        cmd.output()?;

        let dirs = ["/bin", "/sbin", "/usr/bin", "/usr/sbin", "/lib", "/usr/lib", "/etc"];
        for dir in &dirs {
            let mut cmd = Command::new("docker");
            cmd.args(["cp", &format!("distroless-extract:{}", dir), rootfs.to_str().unwrap()]);
            cmd.output()?;
        }

        Command::new("docker").args(["rm", "-f", "distroless-extract"]).output()?;
        Ok(())
    }

    fn extract_custom_base(&self, rootfs: &Path, image: &str) -> Result<()> {
        let container = format!("custom-extract-{}", uuid::Uuid::new_v4());
        let mut cmd = Command::new("docker");
        cmd.args(["create", "--name", &container, image]);
        cmd.output()?;

        let dirs = ["/bin", "/sbin", "/usr/bin", "/usr/sbin", "/lib", "/usr/lib", "/etc"];
        for dir in &dirs {
            let mut cmd = Command::new("docker");
            cmd.args(["cp", &format!("{}:{}", container, dir), rootfs.to_str().unwrap()]);
            let _ = cmd.output();
        }

        Command::new("docker").args(["rm", "-f", &container]).output()?;
        Ok(())
    }

    fn copy_ca_certs(&self, rootfs: &Path) -> Result<()> {
        let mut cmd = Command::new("docker");
        cmd.args(["create", "--name", "ca-extract", "alpine:latest"]);
        cmd.output()?;

        let mut cmd = Command::new("docker");
        cmd.args(["cp", "ca-extract:/etc/ssl/certs", &format!("{}/etc/ssl", rootfs.display())]);
        cmd.output()?;

        Command::new("docker").args(["rm", "-f", "ca-extract"]).output()?;
        Ok(())
    }

    fn copy_tzdata(&self, rootfs: &Path) -> Result<()> {
        let mut cmd = Command::new("docker");
        cmd.args(["create", "--name", "tz-extract", "alpine:latest"]);
        cmd.output()?;

        let mut cmd = Command::new("docker");
        cmd.args(["cp", "tz-extract:/usr/share/zoneinfo", &format!("{}/usr/share", rootfs.display())]);
        cmd.output()?;

        Command::new("docker").args(["rm", "-f", "tz-extract"]).output()?;
        Ok(())
    }

    fn copy_ssl_libs(&self, rootfs: &Path) -> Result<()> {
        let mut cmd = Command::new("docker");
        cmd.args(["create", "--name", "ssl-extract", "alpine:latest"]);
        cmd.output()?;

        for lib in &["libssl.so*", "libcrypto.so*"] {
            let mut cmd = Command::new("docker");
            cmd.args(["cp", &format!("ssl-extract:/usr/lib/{}", lib), &format!("{}/usr/lib/", rootfs.display())]);
            let _ = cmd.output();
        }

        Command::new("docker").args(["rm", "-f", "ssl-extract"]).output()?;
        Ok(())
    }

    fn setup_user(&self, rootfs: &Path, options: &DistrolessOptions) -> Result<()> {
        let etc_passwd = rootfs.join("etc/passwd");
        let etc_group = rootfs.join("etc/group");
        
        std::fs::write(&etc_passwd, format!("{}:x:{}:{}:{}:/home/{}:/bin/sh\n", 
            options.user, options.uid, options.gid, options.user, options.user))?;
        
        std::fs::write(&etc_group, format!("{}:x:{}:\n", options.user, options.gid))?;

        let home = rootfs.join("home").join(&options.user);
        std::fs::create_dir_all(&home)?;
        
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let mut perms = std::fs::metadata(&home)?.permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&home, perms)?;
        }
        Ok(())
    }

    fn setup_directories(&self, rootfs: &Path, options: &DistrolessOptions) -> Result<()> {
        for vol in &options.volumes {
            let path = rootfs.join(vol.trim_start_matches('/'));
            std::fs::create_dir_all(&path)?;
        }
        Ok(())
    }

    fn copy_application(&self, build_dir: &Path, options: &DistrolessOptions) -> Result<()> {
        let rootfs = build_dir.join("rootfs");
        let app_dir = rootfs.join("app");
        std::fs::create_dir_all(&app_dir)?;

        let dest = app_dir.join(&options.app_name);
        std::fs::copy(&options.app_binary, &dest)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let mut perms = std::fs::metadata(&dest)?.permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&dest, perms)?;
        }
        Ok(())
    }

    fn create_dockerfile(&self, build_dir: &Path, options: &DistrolessOptions) -> Result<()> {
        let mut df = String::new();
        
        match options.base {
            DistrolessBase::Scratch => {
                df.push_str("FROM scratch\n");
            }
            DistrolessBase::BusyboxMusl => {
                df.push_str("FROM scratch\n");
                df.push_str("COPY rootfs/ /\n");
            }
            DistrolessBase::GcrDistroless => {
                df.push_str("FROM gcr.io/distroless/static:latest\n");
            }
            DistrolessBase::Custom(ref img) => {
                df.push_str(&format!("FROM {}\n", img));
            }
        }

        df.push_str(&format!("LABEL org.opencontainers.image.title=\"{}\"\n", options.app_name));
        df.push_str(&format!("LABEL org.opencontainers.image.version=\"{}\"\n", options.version));
        
        for (k, v) in &options.labels {
            df.push_str(&format!("LABEL {}={}\n", k, v));
        }

        df.push_str(&format!("USER {}:{}\n", options.uid, options.gid));
        df.push_str("WORKDIR /app\n");

        for (k, v) in &options.env {
            df.push_str(&format!("ENV {}={}\n", k, v));
        }

        for port in &options.exposed_ports {
            df.push_str(&format!("EXPOSE {}\n", port));
        }

        for vol in &options.volumes {
            df.push_str(&format!("VOLUME {}\n", vol));
        }

        if !options.entrypoint.is_empty() {
            df.push_str(&format!("ENTRYPOINT {}\n", serde_json::to_string(&options.entrypoint)?));
        }

        if !options.cmd.is_empty() {
            df.push_str(&format!("CMD {}\n", serde_json::to_string(&options.cmd)?));
        }

        std::fs::write(build_dir.join("Dockerfile"), df)?;
        Ok(())
    }

    fn build_image(&self, build_dir: &Path, options: &DistrolessOptions) -> Result<()> {
        let image_tag = format!("{}:{}", options.app_name, options.version);
        
        let mut cmd = Command::new("docker");
        cmd.args([
            "build",
            "--tag", &image_tag,
            "--file", build_dir.join("Dockerfile").to_str().unwrap(),
            build_dir.to_str().unwrap()
        ]);

        let output = cmd.output().context("Failed to build distroless image")?;
        if !output.status.success() {
            anyhow::bail!("Build failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    fn get_image_digest(&self, image: &str) -> Result<String> {
        let output = Command::new("docker")
            .args(["inspect", "--format", "{{.Id}}", image])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    fn get_image_size(&self, image: &str) -> Result<u64> {
        let output = Command::new("docker")
            .args(["inspect", "--format", "{{.Size}}", image])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().parse()?)
    }

    fn count_layers(&self, image: &str) -> Result<usize> {
        let output = Command::new("docker")
            .args(["inspect", "--format", "{{len .RootFS.Layers}}", image])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().parse()?)
    }

    pub fn build_rust_binary(&self, project_dir: &Path, target: &str) -> Result<PathBuf> {
        let mut cmd = Command::new("cargo");
        cmd.args(["build", "--release", "--target", target]);
        cmd.current_dir(project_dir);
        let output = cmd.output().context("Failed to build Rust binary")?;
        if !output.status.success() {
            anyhow::bail!("Cargo build failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let binary_name = project_dir.file_name().unwrap().to_string_lossy();
        let binary_path = project_dir.join("target").join(target).join("release").join(&*binary_name);
        
        if !binary_path.exists() {
            anyhow::bail!("Binary not found at {}", binary_path.display());
        }
        
        Ok(binary_path)
    }

    pub fn strip_binary(&self, binary: &Path) -> Result<()> {
        let mut cmd = Command::new("strip");
        cmd.arg(binary);
        let output = cmd.output()?;
        if !output.status.success() {
            anyhow::bail!("Strip failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn upx_compress(&self, binary: &Path) -> Result<()> {
        let mut cmd = Command::new("upx");
        cmd.args(["--best", "--lzma", binary.to_str().unwrap()]);
        let output = cmd.output()?;
        if !output.status.success() {
            anyhow::bail!("UPX failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistrolessResult {
    pub image_tag: String,
    pub digest: String,
    pub size: u64,
    pub layers: usize,
}

pub fn create_distroless_rust_template() -> String {
    r#"# Distroless Rust Application Template
# Save as distroless.yaml and customize

app_name: "my-rust-app"
version: "1.0.0"
app_binary: "./target/x86_64-unknown-linux-musl/release/my-rust-app"

base: "busybox-musl"  # scratch, busybox-musl, gcr-distroless

include_ca_certs: true
include_tzdata: true
include_ssl: false

user: "appuser"
uid: 1000
gid: 1000

env:
  RUST_LOG: "info"
  APP_ENV: "production"

entrypoint: ["/app/my-rust-app"]
cmd: ["--help"]

exposed_ports:
  - 8080

volumes:
  - "/data"
  - "/config"

labels:
  org.opencontainers.image.source: "https://github.com/user/my-rust-app"
  org.opencontainers.image.licenses: "MIT"
"#.to_string()
}

pub fn create_dockerfile_static_rust() -> String {
    r#"# Multi-stage build for static Rust binary + distroless
# Stage 1: Build
FROM rust:1.75-alpine AS builder

RUN apk add --no-cache musl-dev openssl-dev pkgconfig

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release --target x86_64-unknown-linux-musl && rm -rf src

COPY src ./src
RUN cargo build --release --target x86_64-unknown-linux-musl

# Strip binary
RUN strip target/x86_64-unknown-linux-musl/release/*

# Stage 2: Distroless
FROM scratch

COPY --from=builder /app/target/x86_64-unknown-linux-musl/release/myapp /app/myapp
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=builder /usr/share/zoneinfo /usr/share/zoneinfo

USER 1000:1000
WORKDIR /app
ENV RUST_LOG=info
EXPOSE 8080
ENTRYPOINT ["/app/myapp"]
"#.to_string()
}

pub fn create_dockerfile_dynamic_rust() -> String {
    r#"# Multi-stage build for dynamic Rust binary + distroless with glibc
# Stage 1: Build
FROM rust:1.75-slim AS builder

RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config libssl-dev && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release && rm -rf src

COPY src ./src
RUN cargo build --release

# Stage 2: Runtime with minimal glibc
FROM gcr.io/distroless/cc-debian12:latest

COPY --from=builder /app/target/release/myapp /app/myapp

USER 1000:1000
WORKDIR /app
ENV RUST_LOG=info
EXPOSE 8080
ENTRYPOINT ["/app/myapp"]
"#.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_distroless_base() {
        assert_eq!(format!("{:?}", DistrolessBase::Scratch), "Scratch");
        assert_eq!(format!("{:?}", DistrolessBase::BusyboxMusl), "BusyboxMusl");
    }

    #[test]
    fn test_dockerfile_generation() {
        let df = create_dockerfile_static_rust();
        assert!(df.contains("FROM rust:1.75-alpine"));
        assert!(df.contains("FROM scratch"));
        assert!(df.contains("x86_64-unknown-linux-musl"));
    }
}