//! Verify ISO image command

use std::fs;
use std::path::Path;
use crate::error::Result;
use crate::util::{sha256_file, sha512_file, gpg_verify_signature};

/// Verify ISO image
pub fn verify_iso(iso_file: &Path, signature: &Option<std::path::PathBuf>, checksums: &Option<std::path::PathBuf>) -> Result<()> {
    println!("Verifying ISO: {}", iso_file.display());
    
    if !iso_file.exists() {
        return Err(crate::error::MkisoError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("ISO file not found: {}", iso_file.display())
        )));
    }
    
    // Verify GPG signature
    if let Some(sig_file) = signature {
        println!("Verifying GPG signature...");
        match gpg_verify_signature(iso_file, sig_file) {
            Ok(true) => println!("  GPG signature: VALID"),
            Ok(false) => {
                println!("  GPG signature: INVALID");
                return Err(crate::error::MkisoError::GpgSigning("GPG signature verification failed".to_string()));
            }
            Err(e) => {
                println!("  GPG signature: ERROR - {}", e);
                return Err(e);
            }
        }
    } else {
        // Check for default signature file
        let default_sig = iso_file.with_extension("iso.asc");
        if default_sig.exists() {
            println!("Verifying GPG signature (default)...");
            match gpg_verify_signature(iso_file, &default_sig) {
                Ok(true) => println!("  GPG signature: VALID"),
                Ok(false) => {
                    println!("  GPG signature: INVALID");
                    return Err(crate::error::MkisoError::GpgSigning("GPG signature verification failed".to_string()));
                }
                Err(e) => {
                    println!("  GPG signature: ERROR - {}", e);
                    return Err(e);
                }
            }
        } else {
            println!("  No GPG signature file provided or found");
        }
    }
    
    // Verify checksums
    if let Some(checksums_file) = checksums {
        println!("Verifying checksums from file...");
        verify_checksums_file(iso_file, checksums_file)?;
    } else {
        // Check for default checksums files
        let sha256_file = iso_file.with_extension("iso.sha256");
        let sha512_file = iso_file.with_extension("iso.sha512");
        
        if sha256_file.exists() {
            println!("Verifying SHA256...");
            verify_checksum_file(iso_file, &sha256_file, "SHA256")?;
        }
        
        if sha512_file.exists() {
            println!("Verifying SHA512...");
            verify_checksum_file(iso_file, &sha512_file, "SHA512")?;
        }
        
        // Also check combined SUMS files
        let sums256 = iso_file.parent().unwrap_or(Path::new(".")).join("SHA256SUMS");
        let sums512 = iso_file.parent().unwrap_or(Path::new(".")).join("SHA512SUMS");
        
        if sums256.exists() {
            println!("Verifying SHA256 from SHA256SUMS...");
            verify_checksums_sums_file(iso_file, &sums256, "SHA256")?;
        }
        
        if sums512.exists() {
            println!("Verifying SHA512 from SHA512SUMS...");
            verify_checksums_sums_file(iso_file, &sums512, "SHA512")?;
        }
    }
    
    // Calculate and display current checksums
    println!("\nCurrent checksums:");
    let sha256 = sha256_file(iso_file)?;
    let sha512 = sha512_file(iso_file)?;
    println!("  SHA256: {}", sha256);
    println!("  SHA512: {}", sha512);
    
    println!("\nVerification completed successfully!");
    Ok(())
}

/// Verify a single checksum file
fn verify_checksum_file(iso_file: &Path, checksum_file: &Path, algo: &str) -> Result<()> {
    let content = fs::read_to_string(checksum_file)?;
    let expected = content.split_whitespace().next()
        .ok_or_else(|| crate::error::MkisoError::Other("Invalid checksum file format".to_string()))?;
    
    let actual = match algo {
        "SHA256" => crate::util::sha256_file(iso_file)?,
        "SHA512" => crate::util::sha512_file(iso_file)?,
        _ => return Err(crate::error::MkisoError::Other("Unknown algorithm".to_string())),
    };
    
    if expected.eq_ignore_ascii_case(&actual) {
        println!("  {}: MATCH", algo);
        Ok(())
    } else {
        println!("  {}: MISMATCH", algo);
        println!("    Expected: {}", expected);
        println!("    Actual:   {}", actual);
        Err(crate::error::MkisoError::ChecksumGeneration(format!("{} checksum mismatch", algo)))
    }
}

/// Verify checksums from SUMS file
fn verify_checksums_sums_file(iso_file: &Path, sums_file: &Path, algo: &str) -> Result<()> {
    let content = fs::read_to_string(sums_file)?;
    let iso_name = iso_file.file_name().unwrap().to_string_lossy();
    
    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[1] == iso_name {
            let expected = parts[0];
            let actual = match algo {
                "SHA256" => crate::util::sha256_file(iso_file)?,
                "SHA512" => crate::util::sha512_file(iso_file)?,
                _ => return Err(crate::error::MkisoError::Other("Unknown algorithm".to_string())),
            };
            
            if expected.eq_ignore_ascii_case(&actual) {
                println!("  {}: MATCH", algo);
                return Ok(());
            } else {
                println!("  {}: MISMATCH", algo);
                println!("    Expected: {}", expected);
                println!("    Actual:   {}", actual);
                return Err(crate::error::MkisoError::ChecksumGeneration(format!("{} checksum mismatch", algo)));
            }
        }
    }
    
    Err(crate::error::MkisoError::Other(format!("ISO not found in {} file", sums_file.display())))
}

/// Verify checksums from a checksums file
fn verify_checksums_file(iso_file: &Path, checksums_file: &Path) -> Result<()> {
    let content = fs::read_to_string(checksums_file)?;
    let iso_name = iso_file.file_name().unwrap().to_string_lossy();
    
    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[1] == iso_name {
            let expected = parts[0];
            let actual = crate::util::sha256_file(iso_file)?;
            
            if expected.eq_ignore_ascii_case(&actual) {
                println!("  SHA256: MATCH");
                return Ok(());
            } else {
                println!("  SHA256: MISMATCH");
                println!("    Expected: {}", expected);
                println!("    Actual:   {}", actual);
                return Err(crate::error::MkisoError::ChecksumGeneration("SHA256 checksum mismatch".to_string()));
            }
        }
    }
    
    Err(crate::error::MkisoError::Other(format!("ISO not found in {} file", checksums_file.display())))
}