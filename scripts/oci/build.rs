#!/usr/bin/env rust
//! OCI Image Builder for xbps packages
//! Builds container images from xbps package templates with full supply chain security

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "oci-builder", version, about = "OCI Image Builder from xbps packages")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Build image from xbps package template
    Build {
        /// Package template file
        #[arg(short, long)]
        template: PathBuf,
        /// Target architecture (x86_64, aarch64, riscv64)
        #[arg(short, long, default_value = "x86_64")]
        arch: String,
        /// Output image tag
        #[arg(short, long)]
        tag: Option<String>,
        /// Enable multi-stage build
        #[arg(long, default_value = "true")]
        multi_stage: bool,
        /// Generate SBOM
        #[arg(long, default_value = "true")]
        sbom: bool,
        /// Sign image
        #[arg(long, default_value = "false")]
        sign: bool,
        /// Scan for vulnerabilities
        #[arg(long, default_value = "true")]
        scan: bool,
        /// Push to registry
        #[arg(long)]
        push: Option<String>,
        /// Use distroless base
        #[arg(long, default_value = "false")]
        distroless: bool,
    },
    /// Generate multi-stage Dockerfile
    GenerateDockerfile {
        #[arg(short, long)]
        template: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value = "true")]
        multi_stage: bool,
        #[arg(long, default_value = "false")]
        distroless: bool,
    },
    /// Generate SBOM for image
    GenerateSbom {
        #[arg(short, long)]
        image: String,
        #[arg(short, long, default_value = "cyclonedx")]
        format: String,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Sign image with cosign
    Sign {
        #[arg(short, long)]
        image: String,
        #[arg(long, default_value = "true")]
        keyless: bool,
        #[arg(long)]
        key: Option<PathBuf>,
    },
    /// Scan image for vulnerabilities
    Scan {
        #[arg(short, long)]
        image: String,
        #[arg(long, default_value = "trivy")]
        scanner: String,
        #[arg(long, default_value = "high")]
        severity: String,
    },
    /// Create multi-arch manifest
    Manifest {
        #[arg(short, long)]
        image: String,
        #[arg(short, long)]
        arches: Vec<String>,
        #[arg(long)]
        push: bool,
    },
    /// Generate Kubernetes deployment
    K8sDeploy {
        #[arg(short, long)]
        image: String,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value = "default")]
        namespace: String,
        #[arg(long)]
        replicas: Option<u32>,
    },
    /// Push to GitHub Container Registry
    PushGhcr {
        #[arg(short, long)]
        image: String,
        #[arg(long)]
        token: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct XbpsTemplate {
    package: PackageInfo,
    dependencies: Vec<Dependency>,
    build: BuildConfig,
    runtime: RuntimeConfig,
    security: SecurityConfig,
    metadata: Metadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PackageInfo {
    name: String,
    version: String,
    revision: String,
    architecture: Vec<String>,
    maintainer: String,
    license: String,
    homepage: Option<String>,
    description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Dependency {
    name: String,
    version: Option<String>,
    kind: DependencyKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum DependencyKind {
    Build,
    Runtime,
    Test,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BuildConfig {
    build_style: String,
    configure_args: Vec<String>,
    make_args: Vec<String>,
    install_args: Vec<String>,
    hostmakedepends: Vec<String>,
    makedepends: Vec<String>,
    checkdepends: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RuntimeConfig {
    entrypoint: Option<Vec<String>>,
    cmd: Option<Vec<String>>,
    env: HashMap<String, String>,
    exposed_ports: Vec<u16>,
    volumes: Vec<String>,
    user: Option<String>,
    workdir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SecurityConfig {
    run_as_non_root: bool,
    read_only_root_fs: bool,
    drop_capabilities: Vec<String>,
    add_capabilities: Vec<String>,
    seccomp_profile: Option<String>,
    apparmor_profile: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Metadata {
    created: String,
    labels: HashMap<String, String>,
    annotations: HashMap<String, String>,
}

struct OciBuilder {
    cache_dir: PathBuf,
    template: XbpsTemplate,
    arch: String,
}

impl OciBuilder {
    fn new(template_path: &Path, arch: String, cache_dir: PathBuf) -> Result<Self> {
        let content = std::fs::read_to_string(template_path)
            .context("Failed to read template")?;
        let template: XbpsTemplate = serde_yaml::from_str(&content)
            .context("Failed to parse template")?;
        Ok(Self { cache_dir, template, arch })
    }

    fn build(&self, options: BuildOptions) -> Result<ImageArtifact> {
        let dockerfile = self.generate_dockerfile(&options)?;
        let dockerfile_path = self.cache_dir.join("Dockerfile");
        std::fs::write(&dockerfile_path, dockerfile)?;

        let image_tag = options.tag.unwrap_or_else(|| {
            format!("{}:{}-{}", self.template.package.name, self.template.package.version, self.arch)
        });

        self.run_build(&dockerfile_path, &image_tag, &options)?;

        let mut artifact = ImageArtifact {
            image_tag: image_tag.clone(),
            digest: self.get_image_digest(&image_tag)?,
            size: self.get_image_size(&image_tag)?,
            layers: vec![],
            sbom: None,
            signature: None,
            scan_results: None,
        };

        if options.sbom {
            artifact.sbom = Some(self.generate_sbom(&image_tag, &options.sbom_format)?);
        }

        if options.scan {
            artifact.scan_results = Some(self.scan_image(&image_tag, &options.scanner, &options.severity)?);
        }

        if options.sign {
            artifact.signature = Some(self.sign_image(&image_tag, options.keyless, options.key_path.as_deref())?);
        }

        if let Some(registry) = options.push {
            self.push_image(&image_tag, &registry, options.ghcr_token.as_deref())?;
        }

        Ok(artifact)
    }

    fn generate_dockerfile(&self, options: &BuildOptions) -> Result<String> {
        let generator = DockerfileGenerator::new(&self.template, self.arch.clone());
        if options.multi_stage {
            generator.generate_multi_stage(options.distroless)
        } else {
            generator.generate_single_stage(options.distroless)
        }
    }

    fn run_build(&self, dockerfile: &Path, tag: &str, options: &BuildOptions) -> Result<()> {
        let mut cmd = Command::new("docker");
        cmd.args(["build", "--platform", &format!("linux/{}", self.arch)]);
        
        if options.cache {
            cmd.args(["--cache-from", &format!("{}:cache", tag)]);
        }

        cmd.args(["-t", tag, "-f", dockerfile.to_str().unwrap(), "."]);
        
        let status = cmd.status().context("Failed to run docker build")?;
        if !status.success() {
            anyhow::bail!("Docker build failed");
        }
        Ok(())
    }

    fn get_image_digest(&self, tag: &str) -> Result<String> {
        let output = Command::new("docker")
            .args(["inspect", "--format", "{{.Id}}", tag])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    fn get_image_size(&self, tag: &str) -> Result<u64> {
        let output = Command::new("docker")
            .args(["inspect", "--format", "{{.Size}}", tag])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().parse()?)
    }

    fn generate_sbom(&self, image: &str, format: &str) -> Result<SbomArtifact> {
        let output_path = self.cache_dir.join(format!("sbom.{}.json", format));
        let mut cmd = Command::new("syft");
        cmd.args(["-o", format, image, "-o", output_path.to_str().unwrap()]);
        let status = cmd.status()?;
        if !status.success() {
            anyhow::bail!("SBOM generation failed");
        }
        Ok(SbomArtifact {
            format: format.to_string(),
            path: output_path,
        })
    }

    fn scan_image(&self, image: &str, scanner: &str, severity: &str) -> Result<ScanResult> {
        let output_path = self.cache_dir.join(format!("scan-{}.json", scanner));
        let mut cmd = match scanner {
            "trivy" => Command::new("trivy"),
            "grype" => Command::new("grype"),
            _ => anyhow::bail!("Unknown scanner: {}", scanner),
        };
        cmd.args(["--format", "json", "--output", output_path.to_str().unwrap(), "--severity", severity, image]);
        let status = cmd.status()?;
        if !status.success() {
            anyhow::bail!("Vulnerability scan failed");
        }
        let content = std::fs::read_to_string(&output_path)?;
        Ok(ScanResult {
            scanner: scanner.to_string(),
            severity: severity.to_string(),
            results: content,
        })
    }

    fn sign_image(&self, image: &str, keyless: bool, key_path: Option<&Path>) -> Result<SignatureArtifact> {
        let mut cmd = Command::new("cosign");
        cmd.args(["sign"]);
        if keyless {
            cmd.args(["--yes"]);
        } else if let Some(key) = key_path {
            cmd.args(["--key", key.to_str().unwrap()]);
        }
        cmd.arg(image);
        let status = cmd.status()?;
        if !status.success() {
            anyhow::bail!("Image signing failed");
        }
        Ok(SignatureArtifact {
            method: if keyless { "keyless" } else { "key" }.to_string(),
            image: image.to_string(),
        })
    }

    fn push_image(&self, image: &str, registry: &str, token: Option<&str>) -> Result<()> {
        let full_tag = format!("{}/{}", registry, image);
        Command::new("docker")
            .args(["tag", image, &full_tag])
            .status()?;
        
        let mut cmd = Command::new("docker");
        cmd.args(["push", &full_tag]);
        if let Some(t) = token {
            cmd.env("GHCR_TOKEN", t);
        }
        let status = cmd.status()?;
        if !status.success() {
            anyhow::bail!("Push to registry failed");
        }
        Ok(())
    }
}

struct DockerfileGenerator {
    template: XbpsTemplate,
    arch: String,
}

impl DockerfileGenerator {
    fn new(template: &XbpsTemplate, arch: String) -> Self {
        Self { template: template.clone(), arch }
    }

    fn generate_multi_stage(&self, distroless: bool) -> Result<String> {
        let mut df = String::new();
        
        // Build stage
        df.push_str(&self.generate_build_stage()?);
        df.push_str("\n\n");
        
        // Runtime stage
        if distroless {
            df.push_str(&self.generate_distroless_runtime_stage()?);
        } else {
            df.push_str(&self.generate_runtime_stage()?);
        }

        Ok(df)
    }

    fn generate_single_stage(&self, distroless: bool) -> Result<String> {
        if distroless {
            self.generate_distroless_single_stage()
        } else {
            self.generate_standard_single_stage()
        }
    }

    fn generate_build_stage(&self) -> Result<String> {
        let base = self.get_base_image("build");
        let mut df = format!("FROM {} AS builder\n", base);
        
        df.push_str(&format!("ARG TARGETARCH={}\n", self.arch));
        df.push_str(&format!("ARG TARGETVARIANT=\n"));
        
        // Install build dependencies
        let build_deps: Vec<_> = self.template.dependencies.iter()
            .filter(|d| matches!(d.kind, DependencyKind::Build | DependencyKind::Runtime))
            .map(|d| d.name.clone())
            .collect();
        
        if !build_deps.is_empty() {
            df.push_str(&format!("RUN xbps-install -Sy {}\n", build_deps.join(" ")));
        }
        
        df.push_str("WORKDIR /build\n");
        df.push_str("COPY . .\n");
        
        // Build steps
        for arg in &self.template.build.configure_args {
            df.push_str(&format!("RUN ./configure {}\n", arg));
        }
        for arg in &self.template.build.make_args {
            df.push_str(&format!("RUN make {}\n", arg));
        }
        for arg in &self.template.build.install_args {
            df.push_str(&format!("RUN make install {}\n", arg));
        }
        
        Ok(df)
    }

    fn generate_runtime_stage(&self) -> Result<String> {
        let base = self.get_base_image("runtime");
        let mut df = format!("FROM {} AS runtime\n", base);
        
        // Install runtime dependencies
        let runtime_deps: Vec<_> = self.template.dependencies.iter()
            .filter(|d| matches!(d.kind, DependencyKind::Runtime))
            .map(|d| d.name.clone())
            .collect();
        
        if !runtime_deps.is_empty() {
            df.push_str(&format!("RUN xbps-install -Sy {}\n", runtime_deps.join(" ")));
        }
        
        df.push_str("COPY --from=builder /usr/local /usr/local\n");
        df.push_str("COPY --from=builder /etc /etc\n");
        
        df.push_str(&self.generate_runtime_config()?);
        
        Ok(df)
    }

    fn generate_distroless_runtime_stage(&self) -> Result<String> {
        let mut df = String::from("FROM scratch AS runtime\n");
        
        // Copy only necessary files from builder
        df.push_str("COPY --from=builder /usr/local/bin /usr/local/bin\n");
        df.push_str("COPY --from=builder /usr/local/lib /usr/local/lib\n");
        df.push_str("COPY --from=builder /lib /lib\n");
        df.push_str("COPY --from=builder /usr/lib /usr/lib\n");
        
        // Add busybox for basic utilities
        df.push_str("COPY --from=busybox:musl /bin /bin\n");
        df.push_str("COPY --from=busybox:musl /sbin /sbin\n");
        df.push_str("COPY --from=busybox:musl /usr/bin /usr/bin\n");
        df.push_str("COPY --from=busybox:musl /usr/sbin /usr/sbin\n");
        
        // Add musl libc
        df.push_str("COPY --from=musl:latest /lib /lib\n");
        df.push_str("COPY --from=musl:latest /usr/lib /usr/lib\n");
        
        df.push_str(&self.generate_runtime_config()?);
        
        Ok(df)
    }

    fn generate_distroless_single_stage(&self) -> Result<String> {
        let mut df = String::from("FROM scratch\n");
        
        df.push_str("COPY --from=busybox:musl /bin /bin\n");
        df.push_str("COPY --from=busybox:musl /sbin /sbin\n");
        df.push_str("COPY --from=busybox:musl /usr/bin /usr/bin\n");
        df.push_str("COPY --from=busybox:musl /usr/sbin /usr/sbin\n");
        df.push_str("COPY --from=musl:latest /lib /lib\n");
        df.push_str("COPY --from=musl:latest /usr/lib /usr/lib\n");
        
        let runtime_deps: Vec<_> = self.template.dependencies.iter()
            .filter(|d| matches!(d.kind, DependencyKind::Runtime))
            .map(|d| d.name.clone())
            .collect();
        
        if !runtime_deps.is_empty() {
            // For distroless, we need to extract packages
            df.push_str(&format!("# Runtime dependencies: {}\n", runtime_deps.join(", ")));
        }
        
        df.push_str(&self.generate_runtime_config()?);
        
        Ok(df)
    }

    fn generate_standard_single_stage(&self) -> Result<String> {
        let base = self.get_base_image("runtime");
        let mut df = format!("FROM {}\n", base);
        
        let all_deps: Vec<_> = self.template.dependencies.iter()
            .map(|d| d.name.clone())
            .collect();
        
        if !all_deps.is_empty() {
            df.push_str(&format!("RUN xbps-install -Sy {}\n", all_deps.join(" ")));
        }
        
        df.push_str(&self.generate_runtime_config()?);
        
        Ok(df)
    }

    fn generate_runtime_config(&self) -> Result<String> {
        let mut config = String::new();
        let rt = &self.template.runtime;
        let sec = &self.template.security;
        let meta = &self.template.metadata;

        if let Some(user) = &rt.user {
            config.push_str(&format!("USER {}\n", user));
        } else if sec.run_as_non_root {
            config.push_str("USER 1000:1000\n");
        }

        if let Some(workdir) = &rt.workdir {
            config.push_str(&format!("WORKDIR {}\n", workdir));
        }

        for (key, value) in &rt.env {
            config.push_str(&format!("ENV {}={}\n", key, value));
        }

        for port in &rt.exposed_ports {
            config.push_str(&format!("EXPOSE {}\n", port));
        }

        for volume in &rt.volumes {
            config.push_str(&format!("VOLUME {}\n", volume));
        }

        if sec.read_only_root_fs {
            config.push_str("READONLY_ROOTFS=true\n");
        }

        if !sec.drop_capabilities.is_empty() {
            config.push_str(&format!("# Drop capabilities: {}\n", sec.drop_capabilities.join(", ")));
        }

        if let Some(entrypoint) = &rt.entrypoint {
            config.push_str(&format!("ENTRYPOINT {}\n", serde_json::to_string(entrypoint)?));
        }

        if let Some(cmd) = &rt.cmd {
            config.push_str(&format!("CMD {}\n", serde_json::to_string(cmd)?));
        }

        for (key, value) in &meta.labels {
            config.push_str(&format!("LABEL {}={}\n", key, value));
        }

        Ok(config)
    }

    fn get_base_image(&self, stage: &str) -> String {
        match (stage, self.arch.as_str()) {
            ("build", "x86_64") => "voidlinux/voidlinux:latest".to_string(),
            ("build", "aarch64") => "voidlinux/voidlinux-aarch64:latest".to_string(),
            ("build", "riscv64") => "voidlinux/voidlinux-riscv64:latest".to_string(),
            ("runtime", "x86_64") => "voidlinux/voidlinux:latest".to_string(),
            ("runtime", "aarch64") => "voidlinux/voidlinux-aarch64:latest".to_string(),
            ("runtime", "riscv64") => "voidlinux/voidlinux-riscv64:latest".to_string(),
            _ => "voidlinux/voidlinux:latest".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
struct BuildOptions {
    tag: Option<String>,
    multi_stage: bool,
    distroless: bool,
    cache: bool,
    sbom: bool,
    sbom_format: String,
    scan: bool,
    scanner: String,
    severity: String,
    sign: bool,
    keyless: bool,
    key_path: Option<PathBuf>,
    push: Option<String>,
    ghcr_token: Option<String>,
}

#[derive(Debug, Serialize)]
struct ImageArtifact {
    image_tag: String,
    digest: String,
    size: u64,
    layers: Vec<LayerInfo>,
    sbom: Option<SbomArtifact>,
    signature: Option<SignatureArtifact>,
    scan_results: Option<ScanResult>,
}

#[derive(Debug, Serialize)]
struct LayerInfo {
    digest: String,
    size: u64,
    command: String,
}

#[derive(Debug, Serialize)]
struct SbomArtifact {
    format: String,
    path: PathBuf,
}

#[derive(Debug, Serialize)]
struct SignatureArtifact {
    method: String,
    image: String,
}

#[derive(Debug, Serialize)]
struct ScanResult {
    scanner: String,
    severity: String,
    results: String,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let cache_dir = PathBuf::from("H:\\rustos\\scripts\\oci\\cache");
    std::fs::create_dir_all(&cache_dir)?;

    match cli.command {
        Commands::Build { template, arch, tag, multi_stage, sbom, sign, scan, push, distroless } => {
            let builder = OciBuilder::new(&template, arch, cache_dir)?;
            let options = BuildOptions {
                tag, multi_stage, distroless, cache: true,
                sbom, sbom_format: "cyclonedx".to_string(),
                scan, scanner: "trivy".to_string(), severity: "high".to_string(),
                sign, keyless: true, key_path: None,
                push, ghcr_token: None,
            };
            let artifact = builder.build(options)?;
            println!("{}", serde_json::to_string_pretty(&artifact)?);
        }
        Commands::GenerateDockerfile { template, output, multi_stage, distroless } => {
            let builder = OciBuilder::new(&template, "x86_64".to_string(), cache_dir)?;
            let options = BuildOptions {
                tag: None, multi_stage, distroless, cache: false,
                sbom: false, sbom_format: "cyclonedx".to_string(),
                scan: false, scanner: "trivy".to_string(), severity: "high".to_string(),
                sign: false, keyless: true, key_path: None,
                push: None, ghcr_token: None,
            };
            let dockerfile = builder.generate_dockerfile(&options)?;
            std::fs::write(&output, dockerfile)?;
            println!("Dockerfile written to {}", output.display());
        }
        Commands::GenerateSbom { image, format, output } => {
            let builder = OciBuilder::new(&PathBuf::from("dummy.yaml"), "x86_64".to_string(), cache_dir)?;
            let sbom = builder.generate_sbom(&image, &format)?;
            if let Some(out) = output {
                std::fs::copy(&sbom.path, out)?;
            }
            println!("SBOM generated: {}", sbom.path.display());
        }
        Commands::Sign { image, keyless, key } => {
            let builder = OciBuilder::new(&PathBuf::from("dummy.yaml"), "x86_64".to_string(), cache_dir)?;
            let sig = builder.sign_image(&image, keyless, key.as_deref())?;
            println!("Image signed: {}", serde_json::to_string_pretty(&sig)?);
        }
        Commands::Scan { image, scanner, severity } => {
            let builder = OciBuilder::new(&PathBuf::from("dummy.yaml"), "x86_64".to_string(), cache_dir)?;
            let result = builder.scan_image(&image, &scanner, &severity)?;
            println!("Scan results: {}", result.results);
        }
        Commands::Manifest { image, arches, push } => {
            create_multiarch_manifest(&image, &arches, push)?;
        }
        Commands::K8sDeploy { image, output, namespace, replicas } => {
            generate_k8s_deployment(&image, &output, &namespace, replicas)?;
        }
        Commands::PushGhcr { image, token } => {
            push_to_ghcr(&image, token.as_deref())?;
        }
    }
    Ok(())
}

fn create_multiarch_manifest(image: &str, arches: &[String], push: bool) -> Result<()> {
    let mut cmd = Command::new("docker");
    cmd.args(["manifest", "create", image]);
    for arch in arches {
        cmd.arg(format!("{}-{}", image, arch));
    }
    let status = cmd.status()?;
    if !status.success() {
        anyhow::bail!("Failed to create manifest");
    }
    
    for arch in arches {
        let mut annotate = Command::new("docker");
        annotate.args(["manifest", "annotate", image, &format!("{}-{}", image, arch), "--arch", arch, "--os", "linux"]);
        annotate.status()?;
    }
    
    if push {
        Command::new("docker").args(["manifest", "push", image]).status()?;
    }
    Ok(())
}

fn generate_k8s_deployment(image: &str, output: &Path, namespace: &str, replicas: Option<u32>) -> Result<()> {
    let deployment = format!(r#"apiVersion: apps/v1
kind: Deployment
metadata:
  name: {name}
  namespace: {namespace}
  labels:
    app: {name}
spec:
  replicas: {replicas}
  selector:
    matchLabels:
      app: {name}
  template:
    metadata:
      labels:
        app: {name}
    spec:
      securityContext:
        runAsNonRoot: true
        runAsUser: 1000
        fsGroup: 1000
      containers:
      - name: {name}
        image: {image}
        imagePullPolicy: IfNotPresent
        securityContext:
          allowPrivilegeEscalation: false
          readOnlyRootFilesystem: true
          capabilities:
            drop:
            - ALL
        ports:
        - containerPort: 8080
        resources:
          requests:
            memory: "64Mi"
            cpu: "100m"
          limits:
            memory: "128Mi"
            cpu: "200m"
---
apiVersion: v1
kind: Service
metadata:
  name: {name}
  namespace: {namespace}
spec:
  selector:
    app: {name}
  ports:
  - port: 80
    targetPort: 8080
  type: ClusterIP
"#, name = image.split(':').next().unwrap_or("app"), namespace = namespace, replicas = replicas.unwrap_or(3), image = image);
    
    std::fs::write(output, deployment)?;
    println!("Kubernetes deployment written to {}", output.display());
    Ok(())
}

fn push_to_ghcr(image: &str, token: Option<&str>) -> Result<()> {
    let ghcr_image = format!("ghcr.io/{}", image);
    Command::new("docker").args(["tag", image, &ghcr_image]).status()?;
    let mut cmd = Command::new("docker");
    cmd.args(["push", &ghcr_image]);
    if let Some(t) = token {
        cmd.env("GHCR_TOKEN", t);
    }
    cmd.status()?;
    println!("Pushed to {}", ghcr_image);
    Ok(())
}