//! OCI integration for WASM containers

use anyhow::Result;
use std::path::PathBuf;
use oci_spec::{runtime::Spec, image::ImageManifest};
use crate::{WasmtimeRuntime, WasmtimeConfig, inspect_module};

/// Create OCI runtime spec for WASM module
pub fn create_wasm_runtime_spec(
    module_path: &PathBuf,
    args: &[String],
    env: &[(String, String)],
    config: &WasmtimeConfig,
) -> Result<Spec> {
    let mut spec = Spec::default();
    
    // Process configuration
    let mut wasmtime_args = vec!["wasmtime".to_string()];
    wasmtime_args.extend(args.iter().cloned());
    
    let mut wasmtime_env = vec![
        "WASMTIME_BACKTRACE_DETAILS=1".to_string(),
    ];
    
    if config.enable_wasi {
        wasmtime_env.push("WASMTIME_WASI=1".to_string());
    }
    
    for (k, v) in env {
        wasmtime_env.push(format!("{}={}", k, v));
    }
    
    spec.process = Some(oci_spec::runtime::Process {
        args: Some(wasmtime_args),
        env: Some(wasmtime_env),
        cwd: Some("/".to_string()),
        user: Some(oci_spec::runtime::User {
            uid: 0,
            gid: 0,
            umask: Some(0o022),
            additional_gids: None,
        }),
        ..Default::default()
    });

    // Root filesystem
    spec.root = Some(oci_spec::runtime::Root {
        path: "/".to_string(),
        readonly: Some(true),
    });

    // Mount the WASM module
    spec.mounts = Some(vec![
        oci_spec::runtime::Mount {
            destination: "/module.wasm".to_string(),
            typ: "bind".to_string(),
            source: module_path.to_string_lossy().to_string(),
            options: Some(vec!["ro".to_string(), "bind".to_string()]),
        },
    ]);

    // Hostname
    spec.hostname = Some("wasmtime".to_string());

    // Resource limits
    spec.linux = Some(oci_spec::runtime::Linux {
        resources: Some(oci_spec::runtime::LinuxResources {
            memory: Some(oci_spec::runtime::LinuxMemory {
                limit: Some(config.max_wasm_memory as i64),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    });

    Ok(spec)
}

/// Create OCI image manifest for WASM module
pub fn create_wasm_image_manifest(
    module_path: &PathBuf,
    name: &str,
    version: &str,
    config: &WasmtimeConfig,
) -> Result<ImageManifest> {
    let module_info = inspect_module(module_path)?;
    
    let mut manifest = ImageManifest::default();
    manifest.schema_version = 2;
    manifest.media_type = Some("application/vnd.oci.image.manifest.v1+json".to_string());
    
    // Config
    let wasm_config = create_wasm_image_config(&module_info, config)?;
    let config_json = serde_json::to_vec(&wasm_config)?;
    let config_digest = format!("sha256:{}", hex::encode(sha2::Sha256::digest(&config_json)));
    
    manifest.config = oci_spec::image::Descriptor {
        media_type: "application/vnd.oci.image.config.v1+json".to_string(),
        size: config_json.len() as u64,
        digest: config_digest,
        ..Default::default()
    };
    
    // Layer with WASM module
    let module_data = std::fs::read(module_path)?;
    let module_digest = format!("sha256:{}", hex::encode(sha2::Sha256::digest(&module_data)));
    
    manifest.layers.push(oci_spec::image::Descriptor {
        media_type: "application/vnd.oci.image.layer.v1.tar+gzip".to_string(),
        size: module_data.len() as u64,
        digest: module_digest,
        annotations: Some({
            let mut ann = std::collections::HashMap::new();
            ann.insert("org.rust.wasm.module".to_string(), "true".to_string());
            ann.insert("org.rust.wasm.component_model".to_string(), config.enable_component_model.to_string());
            ann
        }),
        ..Default::default()
    });
    
    Ok(manifest)
}

/// Create WASM image config
fn create_wasm_image_config(
    module_info: &crate::ModuleInfo,
    config: &WasmtimeConfig,
) -> Result<oci_spec::image::ImageConfiguration> {
    let mut image_config = oci_spec::image::ImageConfiguration::default();
    
    image_config.architecture = Some(oci_spec::image::ImageArch::Wasm32);
    image_config.os = Some(oci_spec::image::ImageOS::Wasi);
    
    image_config.entrypoint = Some(vec!["wasmtime".to_string()]);
    image_config.cmd = Some(vec!["/module.wasm".to_string()]);
    
    image_config.env = Some(vec![
        "WASMTIME_BACKTRACE_DETAILS=1".to_string(),
        format!("WASMTIME_WASI={}", config.enable_wasi),
        format!("WASMTIME_COMPONENT_MODEL={}", config.enable_component_model),
    ]);
    
    image_config.working_dir = Some("/".to_string());
    
    image_config.labels = Some({
        let mut labels = std::collections::HashMap::new();
        labels.insert("org.opencontainers.image.title".to_string(), "WASM Module".to_string());
        labels.insert("org.rust.wasm".to_string(), "true".to_string());
        labels.insert("org.rust.wasm.component_model".to_string(), config.enable_component_model.to_string());
        labels
    });
    
    Ok(image_config)
}

/// WASM image layer
pub struct WasmLayer {
    pub module_path: PathBuf,
    pub digest: String,
    pub size: u64,
}

impl WasmLayer {
    pub fn new(module_path: PathBuf) -> Result<Self> {
        let data = std::fs::read(&module_path)?;
        let digest = format!("sha256:{}", hex::encode(sha2::Sha256::digest(&data)));
        let size = data.len() as u64;
        
        Ok(Self {
            module_path,
            digest,
            size,
        })
    }
}

/// Build WASM container image
pub async fn build_wasm_image(
    runtime: &WasmtimeRuntime,
    module_path: &PathBuf,
    output_path: &PathBuf,
    name: &str,
    version: &str,
) -> Result<()> {
    // Create manifest
    let manifest = create_wasm_image_manifest(module_path, name, version, &runtime.config)?;
    
    // Create layer
    let layer = WasmLayer::new(module_path.clone())?;
    
    // Write image tarball
    write_wasm_image_tarball(output_path, &manifest, &layer, &runtime.config).await?;
    
    Ok(())
}

/// Write WASM image as tarball
async fn write_wasm_image_tarball(
    output_path: &PathBuf,
    manifest: &ImageManifest,
    layer: &WasmLayer,
    config: &WasmtimeConfig,
) -> Result<()> {
    use tar::Builder;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;
    
    let file = std::fs::File::create(output_path)?;
    let mut encoder = GzEncoder::new(file, Compression::default());
    let mut tar = Builder::new(&mut encoder);
    
    // Write manifest
    let manifest_json = serde_json::to_vec_pretty(manifest)?;
    let mut manifest_header = tar::Header::new_gnu();
    manifest_header.set_path("manifest.json")?;
    manifest_header.set_size(manifest_json.len() as u64);
    manifest_header.set_mode(0o644);
    manifest_header.set_cksum();
    tar.append(&manifest_header, &manifest_json[..])?;
    
    // Write layer
    let layer_data = std::fs::read(&layer.module_path)?;
    let mut layer_header = tar::Header::new_gnu();
    layer_header.set_path(&format!("{}", layer.digest))?;
    layer_header.set_size(layer_data.len() as u64);
    layer_header.set_mode(0o644);
    layer_header.set_cksum();
    tar.append(&layer_header, &layer_data[..])?;
    
    // Write config
    let wasm_config = create_wasm_image_config(&crate::inspect_module(&layer.module_path)?, config)?;
    let config_json = serde_json::to_vec_pretty(&wasm_config)?;
    let config_digest = format!("sha256:{}", hex::encode(sha2::Sha256::digest(&config_json)));
    
    let mut config_header = tar::Header::new_gnu();
    config_header.set_path(&config_digest)?;
    config_header.set_size(config_json.len() as u64);
    config_header.set_mode(0o644);
    config_header.set_cksum();
    tar.append(&config_header, &config_json[..])?;
    
    // Write oci-layout
    let layout = serde_json::json!({
        "imageLayoutVersion": "1.0.0"
    });
    let layout_json = serde_json::to_vec(&layout)?;
    let mut layout_header = tar::Header::new_gnu();
    layout_header.set_path("oci-layout")?;
    layout_header.set_size(layout_json.len() as u64);
    layout_header.set_mode(0o644);
    layout_header.set_cksum();
    tar.append(&layout_header, &layout_json[..])?;
    
    tar.finish()?;
    encoder.finish()?;
    
    Ok(())
}

/// Run WASM container from image
pub async fn run_wasm_from_image(
    runtime: &WasmtimeRuntime,
    image_path: &PathBuf,
    args: &[String],
) -> Result<crate::RunResult> {
    // Extract and run
    let temp_dir = tempfile::tempdir()?;
    extract_wasm_image(image_path, temp_dir.path()).await?;
    
    let module_path = temp_dir.path().join("module.wasm");
    runtime.run_module(&module_path, args, &[]).await
}

/// Extract WASM image tarball
async fn extract_wasm_image(image_path: &PathBuf, output_dir: &PathBuf) -> Result<()> {
    use tar::Archive;
    use flate2::read::GzDecoder;
    use std::fs::File;
    
    let file = File::open(image_path)?;
    let decoder = GzDecoder::new(file);
    let mut archive = Archive::new(decoder);
    archive.unpack(output_dir)?;
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_wasm_runtime_spec() {
        let config = WasmtimeConfig::default();
        let spec = create_wasm_runtime_spec(
            &PathBuf::from("/test/module.wasm"),
            &["--help".to_string()],
            &[],
            &config,
        ).unwrap();
        
        assert!(spec.process.is_some());
        assert!(spec.mounts.is_some());
    }
}