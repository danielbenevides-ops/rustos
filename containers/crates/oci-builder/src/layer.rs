//! Layer creation for OCI images

use std::path::{Path, PathBuf};
use anyhow::Result;
use tracing::info;
use sha2::{Sha256, Digest};
use tokio::fs;
use walkdir::WalkDir;

/// Layer representation
#[derive(Debug, Clone)]
pub struct Layer {
    pub name: String,
    pub digest: String,
    pub size: u64,
    pub path: PathBuf,
    pub media_type: String,
}

/// Layer specification
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct LayerSpec {
    pub name: String,
    pub paths: Vec<String>,
    pub exclude: Vec<String>,
}

/// Create layers from rootfs
pub async fn create_layers(rootfs: &Path, specs: &[LayerSpec]) -> Result<Vec<Layer>> {
    let mut layers = Vec::new();

    for spec in specs {
        info!("Creating layer: {}", spec.name);
        let layer = create_layer(rootfs, spec).await?;
        layers.push(layer);
    }

    Ok(layers)
}

/// Create a single layer
async fn create_layer(rootfs: &Path, spec: &LayerSpec) -> Result<Layer> {
    let temp_dir = tempfile::tempdir()?;
    let layer_dir = temp_dir.path().join(&spec.name);
    fs::create_dir_all(&layer_dir).await?;

    // Copy specified paths
    for path_str in &spec.paths {
        let src = rootfs.join(path_str.strip_prefix('/').unwrap_or(path_str));
        let dst = layer_dir.join(path_str.strip_prefix('/').unwrap_or(path_str));
        
        if src.exists() {
            copy_with_excludes(&src, &dst, &spec.exclude).await?;
        }
    }

    // Create tar archive
    let tar_path = temp_dir.path().join(format!("{}.tar", spec.name));
    create_tar(&layer_dir, &tar_path).await?;

    // Calculate digest and size
    let digest = calculate_digest(&tar_path).await?;
    let size = fs::metadata(&tar_path).await?.len();

    // Move to permanent location
    let final_path = rootfs.parent().unwrap().join(format!("{}-{}.tar", spec.name, &digest[..12]));
    fs::move_file(&tar_path, &final_path).await?;

    Ok(Layer {
        name: spec.name.clone(),
        digest,
        size,
        path: final_path,
        media_type: "application/vnd.oci.image.layer.v1.tar+gzip".to_string(),
    })
}

/// Copy directory with excludes
async fn copy_with_excludes(src: &Path, dst: &Path, excludes: &[String]) -> Result<()> {
    if src.is_file() {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).await?;
        }
        fs::copy(src, dst).await?;
    } else if src.is_dir() {
        fs::create_dir_all(dst).await?;
        
        for entry in WalkDir::new(src) {
            let entry = entry?;
            let rel_path = entry.path().strip_prefix(src)?;
            
            // Check excludes
            let skip = excludes.iter().any(|ex| rel_path.starts_with(ex));
            if skip { continue; }
            
            let target = dst.join(rel_path);
            if entry.file_type().is_dir() {
                fs::create_dir_all(target).await?;
            } else {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).await?;
                }
                fs::copy(entry.path(), target).await?;
            }
        }
    }
    
    Ok(())
}

/// Create tar archive
async fn create_tar(src: &Path, dst: &Path) -> Result<()> {
    let file = fs::File::create(dst).await?;
    let mut archive = tar::Builder::new(file);
    archive.append_dir_all(".", src)?;
    archive.finish()?;
    Ok(())
}

/// Calculate SHA256 digest
async fn calculate_digest(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 8192];
    
    loop {
        let n = tokio::io::AsyncReadExt::read(&mut file, &mut buffer).await?;
        if n == 0 { break; }
        hasher.update(&buffer[..n]);
    }
    
    Ok(format!("sha256:{}", hex::encode(hasher.finalize())))
}

/// Compress layer with gzip
pub async fn compress_layer(layer: &Layer) -> Result<Layer> {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;
    
    let input = fs::read(&layer.path).await?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&input)?;
    let compressed = encoder.finish()?;
    
    let compressed_path = layer.path.with_extension("tar.gz");
    fs::write(&compressed_path, compressed).await?;
    
    let digest = calculate_digest(&compressed_path).await?;
    let size = fs::metadata(&compressed_path).await?.len();
    
    Ok(Layer {
        name: layer.name.clone(),
        digest,
        size,
        path: compressed_path,
        media_type: "application/vnd.oci.image.layer.v1.tar+gzip".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_calculate_digest() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("test.txt");
        fs::write(&file, b"hello world").await.unwrap();
        
        let digest = calculate_digest(&file).await.unwrap();
        assert!(digest.starts_with("sha256:"));
    }
}