//! Courgette delta implementation for executable files.

use portable_core::{Error, Result, Hash, HashAlgorithm, CompressionAlgorithm, DeltaAlgorithm, DeltaMetadata};
use crate::patch::{DeltaPatch, PatchFormat, PatchMetadata};

/// Courgette delta generator/applier
pub struct CourgetteDelta;

impl CourgetteDelta {
    /// Check if courgette is available
    pub fn is_available() -> bool {
        // Check if courgette library is available
        true // Assuming it's compiled in
    }

    /// Generate courgette delta
    pub fn generate(old: &[u8], new: &[u8]) -> Result<Vec<u8>> {
        // Check if files are executables (ELF, PE, Mach-O)
        if !Self::is_executable(old) || !Self::is_executable(new) {
            return Err(Error::Unsupported("Courgette only works on executable files".into()));
        }

        let mut patch = Vec::new();
        courgette::generate(old, new, &mut patch)
            .map_err(|e| Error::Delta(format!("Courgette generation failed: {}", e)))?;
        
        Ok(patch)
    }

    /// Apply courgette delta
    pub fn apply(old: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
        let mut new = Vec::new();
        courgette::apply(old, patch, &mut new)
            .map_err(|e| Error::PatchFailed(format!("Courgette apply failed: {}", e)))?;
        
        Ok(new)
    }

    /// Check if data is an executable
    fn is_executable(data: &[u8]) -> bool {
        if data.len() < 4 {
            return false;
        }
        
        // ELF
        if &data[0..4] == b"\x7fELF" {
            return true;
        }
        
        // PE (Windows)
        if &data[0..2] == b"MZ" {
            return true;
        }
        
        // Mach-O (macOS)
        if data.len() >= 4 {
            let magic = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
            if magic == 0xfeedface || magic == 0xfeedfacf || magic == 0xcefaedfe || magic == 0xcffaedfe {
                return true;
            }
        }
        
        false
    }

    /// Create DeltaPatch with courgette
    pub fn create_patch(old: &[u8], new: &[u8], source_path: String, target_path: String) -> Result<DeltaPatch> {
        let patch_data = Self::generate(old, new)?;
        
        let source_hash = Hash::compute(old, HashAlgorithm::Blake3);
        let target_hash = Hash::compute(new, HashAlgorithm::Blake3);
        
        let metadata = DeltaMetadata::new(
            DeltaAlgorithm::Courgette,
            source_hash,
            target_hash,
            old.len() as u64,
            new.len() as u64,
            patch_data.len() as u64,
        );
        
        let patch_metadata = PatchMetadata::new(metadata);
        
        Ok(DeltaPatch {
            metadata: patch_metadata,
            data: patch_data,
            format: PatchFormat::SingleFile,
            source_path,
            target_path,
            permissions: None,
            is_executable: true,
            is_symlink: false,
            symlink_target: None,
        })
    }
}

/// Ensemble patch (for multiple related executables)
pub struct EnsemblePatch {
    patches: Vec<DeltaPatch>,
}

impl EnsemblePatch {
    pub fn new() -> Self {
        Self { patches: Vec::new() }
    }

    pub fn add_patch(&mut self, patch: DeltaPatch) {
        self.patches.push(patch);
    }

    pub fn total_size(&self) -> u64 {
        self.patches.iter().map(|p| p.size()).sum()
    }

    pub fn verify_all(&self) -> Result<()> {
        for patch in &self.patches {
            patch.verify()?;
        }
        Ok(())
    }
}

impl Default for EnsemblePatch {
    fn default() -> Self {
        Self::new()
    }
}

/// Courgette stream processor for large files
pub struct CourgetteStreamProcessor {
    chunk_size: usize,
}

impl CourgetteStreamProcessor {
    pub fn new(chunk_size: usize) -> Self {
        Self { chunk_size }
    }

    /// Generate delta in streaming fashion
    pub fn generate_stream<R: std::io::Read, W: std::io::Write>(
        &self,
        old: &mut R,
        new: &mut R,
        patch: &mut W,
    ) -> Result<()> {
        // This would implement streaming courgette
        // For now, return unsupported
        Err(Error::Unsupported("Streaming courgette not implemented".into()))
    }
}