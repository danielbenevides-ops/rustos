#!/usr/bin/env pwsh
# Full Workflow Example - OCI Image Builder (PowerShell)
# Demonstrates all features in a complete pipeline

param(
    [string]$GhcrToken = $env:GHCR_TOKEN,
    [string]$Owner = "rustos",
    [string]$Repo = "rustos-demo",
    [string]$AppName = "rustos-demo",
    [string]$Version = "1.0.0"
)

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$WorkDir = Join-Path (Split-Path $ScriptDir) "work"
New-Item -ItemType Directory -Path $WorkDir -Force | Out-Null

Write-Host "========================================" -ForegroundColor Green
Write-Host "OCI Image Builder - Full Workflow Demo" -ForegroundColor Green
Write-Host "========================================" -ForegroundColor Green

$Archs = @("x86_64", "aarch64", "riscv64")

# Step 1: Create package template
Write-Host ""
Write-Host "Step 1: Creating package template..." -ForegroundColor Cyan
$TemplatePath = Join-Path $WorkDir "package.yaml"
@"
package:
  name: "rustos-demo"
  version: "1.0.0"
  revision: "1"
  architecture:
    - "x86_64"
    - "aarch64"
    - "riscv64"
  maintainer: "RustOS Team <team@rustos.org>"
  license: "MIT"
  homepage: "https://github.com/rustos/rustos-demo"
  description: "Demo application for OCI Image Builder"

dependencies:
  - name: "gcc"
    kind: "build"
  - name: "make"
    kind: "build"
  - name: "pkg-config"
    kind: "build"
  - name: "musl-devel"
    kind: "build"
  - name: "musl"
    kind: "runtime"
  - name: "ca-certificates"
    kind: "runtime"
  - name: "tzdata"
    kind: "runtime"

build:
  build_style: "gnu-configure"
  configure_args:
    - "--prefix=/usr/local"
    - "--disable-static"
    - "--enable-shared"
  make_args:
    - "-j\$(nproc)"
  install_args:
    - "DESTDIR=/build/destdir"

runtime:
  entrypoint: ["/usr/local/bin/rustos-demo"]
  cmd: ["--help"]
  env:
    RUST_LOG: "info"
    APP_ENV: "production"
  exposed_ports:
    - 8080
    - 8443
  volumes:
    - "/data"
    - "/config"
  user: "appuser"
  workdir: "/app"

security:
  run_as_non_root: true
  read_only_root_fs: true
  drop_capabilities:
    - "ALL"
  add_capabilities: []
  seccomp_profile: "runtime/default"
  apparmor_profile: "runtime/default"

metadata:
  created: "2026-01-01T00:00:00Z"
  labels:
    org.opencontainers.image.title: "rustos-demo"
    org.opencontainers.image.description: "Demo application for OCI Image Builder"
    org.opencontainers.image.version: "1.0.0"
    org.opencontainers.image.authors: "RustOS Team <team@rustos.org>"
    org.opencontainers.image.licenses: "MIT"
    org.opencontainers.image.source: "https://github.com/rustos/rustos-demo"
    org.opencontainers.image.vendor: "RustOS"
    org.opencontainers.image.base.name: "voidlinux/voidlinux"
  annotations:
    io.github.rustos.builder: "oci-builder"
    io.github.rustos.version: "0.1.0"
"@ | Set-Content $TemplatePath -Encoding UTF8

# Step 2: Generate multi-stage Dockerfile
Write-Host ""
Write-Host "Step 2: Generating multi-stage Dockerfile..." -ForegroundColor Cyan
$DockerfilePath = Join-Path $WorkDir "Dockerfile.multi"
oci-builder generate-dockerfile `
  --template $TemplatePath `
  --output $DockerfilePath `
  --multi-stage $true `
  --distroless $false

Write-Host "Dockerfile generated at $DockerfilePath" -ForegroundColor Green

# Step 3: Build for each architecture
Write-Host ""
Write-Host "Step 3: Building images for each architecture..." -ForegroundColor Cyan
$ManifestTags = @()
foreach ($Arch in $Archs) {
    Write-Host "Building for $Arch..." -ForegroundColor Yellow
    $Tag = "${AppName}:${Version}-${Arch}"
    $ManifestTags += $Tag
    
    oci-builder build `
      --template $TemplatePath `
      --arch $Arch `
      --tag $Tag `
      --multi-stage $true `
      --sbom $true `
      --sbom-format cyclonedx `
      --sign $false `
      --scan $true `
      --scanner trivy `
      --severity high `
      --distroless $false `
      --cache $true
}

# Step 4: Create multi-arch manifest
Write-Host ""
Write-Host "Step 4: Creating multi-arch manifest..." -ForegroundColor Cyan
oci-builder manifest `
  --image "${AppName}:${Version}" `
  --arches $Archs `
  --push $false

# Step 5: Generate SBOMs
Write-Host ""
Write-Host "Step 5: Generating SBOMs..." -ForegroundColor Cyan
oci-builder generate-sbom `
  --image "${AppName}:${Version}" `
  --format cyclonedx `
  --output (Join-Path $WorkDir "sbom.cdx.json")

oci-builder generate-sbom `
  --image "${AppName}:${Version}" `
  --format spdx `
  --output (Join-Path $WorkDir "sbom.spdx.json")

# Step 6: Sign the image
Write-Host ""
Write-Host "Step 6: Signing image (keyless)..." -ForegroundColor Cyan
oci-builder sign `
  --image "${AppName}:${Version}" `
  --keyless $true

# Step 7: Vulnerability scan
Write-Host ""
Write-Host "Step 7: Running vulnerability scans..." -ForegroundColor Cyan
oci-builder scan `
  --image "${AppName}:${Version}" `
  --scanner trivy `
  --severity high `
  --format sarif `
  --output (Join-Path $WorkDir "trivy-results.sarif")

oci-builder scan `
  --image "${AppName}:${Version}" `
  --scanner grype `
  --severity high `
  --format json `
  --output (Join-Path $WorkDir "grype-results.json")

# Step 8: Generate Kubernetes manifests
Write-Host ""
Write-Host "Step 8: Generating Kubernetes deployment manifests..." -ForegroundColor Cyan
$K8sDir = Join-Path $WorkDir "k8s"
oci-builder k8s-deploy `
  --image "${AppName}:${Version}" `
  --output $K8sDir `
  --namespace "production" `
  --replicas 3 `
  --production $true

# Step 9: Generate runtime configs
Write-Host ""
Write-Host "Step 9: Generating container runtime configs..." -ForegroundColor Cyan
oci-builder gen-crio-config `
  --output (Join-Path $WorkDir "crio.conf") `
  --cgroup-v2 $true

oci-builder gen-containerd-config `
  --output (Join-Path $WorkDir "containerd.toml") `
  --systemd-cgroup $true `
  --sandbox-image "registry.k8s.io/pause:3.9"

# Step 10: Push to GHCR
Write-Host ""
if ($GhcrToken) {
    Write-Host "Step 10: Pushing to GHCR..." -ForegroundColor Cyan
    oci-builder push-ghcr `
      --image "${AppName}:${Version}" `
      --owner $Owner `
      --repo $Repo `
      --tags "${Version},latest" `
      --token $GhcrToken
} else {
    Write-Host "Step 10: Skipping GHCR push (no GHCR_TOKEN provided)" -ForegroundColor Yellow
    Write-Host "To push: \$env:GHCR_TOKEN='your_token'; .\full_workflow.ps1" -ForegroundColor Cyan
}

# Summary
Write-Host ""
Write-Host "========================================" -ForegroundColor Green
Write-Host "Workflow Complete!" -ForegroundColor Green
Write-Host "========================================" -ForegroundColor Green
Write-Host ""
Write-Host "Generated artifacts:" -ForegroundColor Cyan
Write-Host "  - Dockerfile: $DockerfilePath" -ForegroundColor White
Write-Host "  - Images: $($ManifestTags -join ', ')" -ForegroundColor White
Write-Host "  - Multi-arch manifest: ${AppName}:${Version}" -ForegroundColor White
Write-Host "  - SBOMs: $WorkDir\sbom.cdx.json, $WorkDir\sbom.spdx.json" -ForegroundColor White
Write-Host "  - Scan results: $WorkDir\trivy-results.sarif, $WorkDir\grype-results.json" -ForegroundColor White
Write-Host "  - K8s manifests: $K8sDir\" -ForegroundColor White
Write-Host "  - CRI-O config: $WorkDir\crio.conf" -ForegroundColor White
Write-Host "  - containerd config: $WorkDir\containerd.toml" -ForegroundColor White
Write-Host ""
Write-Host "To deploy to Kubernetes:" -ForegroundColor Green
Write-Host "  kubectl apply -k $K8sDir/" -ForegroundColor White
Write-Host ""
Write-Host "To run locally:" -ForegroundColor Green
Write-Host "  docker run -p 8080:8080 ${AppName}:${Version}" -ForegroundColor White