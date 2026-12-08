//! Compression Support
//!
//! Supports zstd, gzip, xz, lz4 compression algorithms

use anyhow::{Context, Result};
use std::io::{Read, Write};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Algorithm {
    Zstd,
    Gzip,
    Xz,
    Lz4,
    None,
}

impl Algorithm {
    pub fn extension(&self) -> &'static str {
        match self {
            Algorithm::Zstd => "zst",
            Algorithm::Gzip => "gz",
            Algorithm::Xz => "xz",
            Algorithm::Lz4 => "lz4",
            Algorithm::None => "",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_lowercase().as_str() {
            "zst" | "zstd" => Some(Algorithm::Zstd),
            "gz" | "gzip" => Some(Algorithm::Gzip),
            "xz" => Some(Algorithm::Xz),
            "lz4" => Some(Algorithm::Lz4),
            _ => None,
        }
    }

    pub fn is_available(&self) -> bool {
        match self {
            Algorithm::Zstd => cfg!(feature = "zstd"),
            Algorithm::Gzip => cfg!(feature = "gzip"),
            Algorithm::Xz => cfg!(feature = "xz"),
            Algorithm::Lz4 => cfg!(feature = "lz4"),
            Algorithm::None => true,
        }
    }
}

impl Default for Algorithm {
    fn default() -> Self {
        // Prefer zstd if available
        if cfg!(feature = "zstd") {
            Algorithm::Zstd
        } else if cfg!(feature = "gzip") {
            Algorithm::Gzip
        } else if cfg!(feature = "xz") {
            Algorithm::Xz
        } else if cfg!(feature = "lz4") {
            Algorithm::Lz4
        } else {
            Algorithm::None
        }
    }
}

pub struct Compressor {
    algorithm: Algorithm,
    level: i32,
    threads: usize,
}

impl Compressor {
    pub fn new(algorithm: Algorithm) -> Self {
        Self {
            algorithm,
            level: Self::default_level(algorithm),
            threads: num_cpus::get(),
        }
    }

    pub fn with_level(mut self, level: i32) -> Self {
        self.level = level.clamp(Self::min_level(self.algorithm), Self::max_level(self.algorithm));
        self
    }

    pub fn with_threads(mut self, threads: usize) -> Self {
        self.threads = threads.clamp(1, num_cpus::get());
        self
    }

    fn default_level(algo: Algorithm) -> i32 {
        match algo {
            Algorithm::Zstd => 3,
            Algorithm::Gzip => 6,
            Algorithm::Xz => 6,
            Algorithm::Lz4 => 3,
            Algorithm::None => 0,
        }
    }

    fn min_level(algo: Algorithm) -> i32 {
        match algo {
            Algorithm::Zstd => -131072, // zstd ultra-fast
            Algorithm::Gzip => 1,
            Algorithm::Xz => 0,
            Algorithm::Lz4 => 1,
            Algorithm::None => 0,
        }
    }

    fn max_level(algo: Algorithm) -> i32 {
        match algo {
            Algorithm::Zstd => 22,
            Algorithm::Gzip => 9,
            Algorithm::Xz => 9,
            Algorithm::Lz4 => 12,
            Algorithm::None => 0,
        }
    }

    pub fn compress(&self, input: &[u8]) -> Result<Vec<u8>> {
        match self.algorithm {
            Algorithm::Zstd => self.compress_zstd(input),
            Algorithm::Gzip => self.compress_gzip(input),
            Algorithm::Xz => self.compress_xz(input),
            Algorithm::Lz4 => self.compress_lz4(input),
            Algorithm::None => Ok(input.to_vec()),
        }
    }

    pub fn compress_to_file(&self, input: &[u8], output: &Path) -> Result<()> {
        let compressed = self.compress(input)?;
        std::fs::write(output, compressed)
            .with_context(|| format!("Failed to write compressed file to {}", output.display()))
    }

    pub fn decompress(&self, input: &[u8]) -> Result<Vec<u8>> {
        match self.algorithm {
            Algorithm::Zstd => self.decompress_zstd(input),
            Algorithm::Gzip => self.decompress_gzip(input),
            Algorithm::Xz => self.decompress_xz(input),
            Algorithm::Lz4 => self.decompress_lz4(input),
            Algorithm::None => Ok(input.to_vec()),
        }
    }

    pub fn decompress_file(&self, input: &Path, output: &Path) -> Result<()> {
        let data = std::fs::read(input)
            .with_context(|| format!("Failed to read compressed file from {}", input.display()))?;
        let decompressed = self.decompress(&data)?;
        std::fs::write(output, decompressed)
            .with_context(|| format!("Failed to write decompressed file to {}", output.display()))
    }

    // Zstd implementation
    #[cfg(feature = "zstd")]
    fn compress_zstd(&self, input: &[u8]) -> Result<Vec<u8>> {
        use zstd::stream::write::Encoder;
        use std::io::Write;

        let mut encoder = Encoder::new(Vec::new(), self.level)
            .context("Failed to create zstd encoder")?;
        if self.threads > 1 {
            encoder.multithread(self.threads as u32)
                .context("Failed to set zstd multithreading")?;
        }
        encoder.write_all(input)
            .context("Failed to write data to zstd encoder")?;
        encoder.finish()
            .context("Failed to finish zstd compression")
    }

    #[cfg(not(feature = "zstd"))]
    fn compress_zstd(&self, _input: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("zstd feature not enabled")
    }

    #[cfg(feature = "zstd")]
    fn decompress_zstd(&self, input: &[u8]) -> Result<Vec<u8>> {
        use zstd::stream::read::Decoder;
        use std::io::Read;

        let mut decoder = Decoder::new(input)
            .context("Failed to create zstd decoder")?;
        let mut output = Vec::new();
        decoder.read_to_end(&mut output)
            .context("Failed to decompress zstd data")?;
        Ok(output)
    }

    #[cfg(not(feature = "zstd"))]
    fn decompress_zstd(&self, _input: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("zstd feature not enabled")
    }

    // Gzip implementation
    #[cfg(feature = "gzip")]
    fn compress_gzip(&self, input: &[u8]) -> Result<Vec<u8>> {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;

        let mut encoder = GzEncoder::new(Vec::new(), Compression::new(self.level as u32));
        encoder.write_all(input)
            .context("Failed to write data to gzip encoder")?;
        encoder.finish()
            .context("Failed to finish gzip compression")
    }

    #[cfg(not(feature = "gzip"))]
    fn compress_gzip(&self, _input: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("gzip feature not enabled")
    }

    #[cfg(feature = "gzip")]
    fn decompress_gzip(&self, input: &[u8]) -> Result<Vec<u8>> {
        use flate2::read::GzDecoder;
        use std::io::Read;

        let mut decoder = GzDecoder::new(input);
        let mut output = Vec::new();
        decoder.read_to_end(&mut output)
            .context("Failed to decompress gzip data")?;
        Ok(output)
    }

    #[cfg(not(feature = "gzip"))]
    fn decompress_gzip(&self, _input: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("gzip feature not enabled")
    }

    // XZ implementation
    #[cfg(feature = "xz")]
    fn compress_xz(&self, input: &[u8]) -> Result<Vec<u8>> {
        use xz2::write::XzEncoder;
        use std::io::Write;

        let mut encoder = XzEncoder::new(Vec::new(), self.level as u32);
        encoder.write_all(input)
            .context("Failed to write data to xz encoder")?;
        encoder.finish()
            .context("Failed to finish xz compression")
    }

    #[cfg(not(feature = "xz"))]
    fn compress_xz(&self, _input: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("xz feature not enabled")
    }

    #[cfg(feature = "xz")]
    fn decompress_xz(&self, input: &[u8]) -> Result<Vec<u8>> {
        use xz2::read::XzDecoder;
        use std::io::Read;

        let mut decoder = XzDecoder::new(input);
        let mut output = Vec::new();
        decoder.read_to_end(&mut output)
            .context("Failed to decompress xz data")?;
        Ok(output)
    }

    #[cfg(not(feature = "xz"))]
    fn decompress_xz(&self, _input: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("xz feature not enabled")
    }

    // LZ4 implementation
    #[cfg(feature = "lz4")]
    fn compress_lz4(&self, input: &[u8]) -> Result<Vec<u8>> {
        use lzzzz::lz4::block::compress;

        // Use a simple acceleration level (1-10, higher = faster but less compression)
        let acceleration = match self.level {
            1..=4 => 4,
            5..=9 => 1,
            10..=12 => 1,
            _ => 1,
        };

        // Allocate output buffer (max compressed size is input size + 0.4% + 16 bytes)
        let max_dst_size = input.len() + (input.len() / 255) + 16;
        let mut dst = vec![0u8; max_dst_size];
        let compressed_size = compress(input, &mut dst, acceleration)
            .map_err(|e| anyhow::anyhow!("LZ4 compression failed: {}", e))?;
        dst.truncate(compressed_size);
        Ok(dst)
    }

    #[cfg(not(feature = "lz4"))]
    fn compress_lz4(&self, _input: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("lz4 feature not enabled")
    }

    #[cfg(feature = "lz4")]
    fn decompress_lz4(&self, input: &[u8]) -> Result<Vec<u8>> {
        use lzzzz::lz4::block::decompress;

        // For decompression, we need to know the output size
        // Allocate a reasonable buffer (heuristic: max 4x expansion for LZ4)
        let mut dst = vec![0u8; input.len() * 4];
        let decompressed_size = decompress(input, &mut dst)
            .map_err(|e| anyhow::anyhow!("LZ4 decompression failed: {}", e))?;
        dst.truncate(decompressed_size);
        Ok(dst)
    }

    #[cfg(not(feature = "lz4"))]
    fn decompress_lz4(&self, _input: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("lz4 feature not enabled")
    }
}

pub struct StreamingCompressor {
    algorithm: Algorithm,
    level: i32,
}

impl StreamingCompressor {
    pub fn new(algorithm: Algorithm, level: i32) -> Self {
        Self { algorithm, level }
    }

    pub fn compress_reader<R: Read, W: Write>(&self, mut reader: R, mut writer: W) -> Result<u64> {
        match self.algorithm {
            Algorithm::Zstd => self.compress_zstd_stream(reader, writer),
            Algorithm::Gzip => self.compress_gzip_stream(reader, writer),
            Algorithm::Xz => self.compress_xz_stream(reader, writer),
            Algorithm::Lz4 => self.compress_lz4_stream(reader, writer),
            Algorithm::None => {
                let mut buffer = vec![0u8; 64 * 1024];
                let mut total = 0;
                loop {
                    let n = reader.read(&mut buffer)?;
                    if n == 0 { break; }
                    writer.write_all(&buffer[..n])?;
                    total += n as u64;
                }
                Ok(total)
            }
        }
    }

    #[cfg(feature = "zstd")]
    fn compress_zstd_stream<R: Read, W: Write>(&self, mut reader: R, writer: W) -> Result<u64> {
        use zstd::stream::write::Encoder;
        use std::io::Write;

        let mut encoder = Encoder::new(writer, self.level)
            .context("Failed to create zstd encoder")?;
        let mut buffer = vec![0u8; 64 * 1024];
        let mut total = 0;
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 { break; }
            encoder.write_all(&buffer[..n])?;
            total += n as u64;
        }
        encoder.finish()?;
        Ok(total)
    }

    #[cfg(not(feature = "zstd"))]
    fn compress_zstd_stream<R: Read, W: Write>(&self, _reader: R, _writer: W) -> Result<u64> {
        anyhow::bail!("zstd feature not enabled")
    }

    #[cfg(feature = "gzip")]
    fn compress_gzip_stream<R: Read, W: Write>(&self, mut reader: R, writer: W) -> Result<u64> {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;

        let mut encoder = GzEncoder::new(writer, Compression::new(self.level as u32));
        let mut buffer = vec![0u8; 64 * 1024];
        let mut total = 0;
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 { break; }
            encoder.write_all(&buffer[..n])?;
            total += n as u64;
        }
        encoder.finish()?;
        Ok(total)
    }

    #[cfg(not(feature = "gzip"))]
    fn compress_gzip_stream<R: Read, W: Write>(&self, _reader: R, _writer: W) -> Result<u64> {
        anyhow::bail!("gzip feature not enabled")
    }

    #[cfg(feature = "xz")]
    fn compress_xz_stream<R: Read, W: Write>(&self, mut reader: R, writer: W) -> Result<u64> {
        use xz2::write::XzEncoder;
        use std::io::Write;

        let mut encoder = XzEncoder::new(writer, self.level as u32);
        let mut buffer = vec![0u8; 64 * 1024];
        let mut total = 0;
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 { break; }
            encoder.write_all(&buffer[..n])?;
            total += n as u64;
        }
        encoder.finish()?;
        Ok(total)
    }

    #[cfg(not(feature = "xz"))]
    fn compress_xz_stream<R: Read, W: Write>(&self, _reader: R, _writer: W) -> Result<u64> {
        anyhow::bail!("xz feature not enabled")
    }

    #[cfg(feature = "lz4")]
    fn compress_lz4_stream<R: Read, W: Write>(&self, mut reader: R, mut writer: W) -> Result<u64> {
        use lzzzz::lz4::block::compress;
        use std::io::Read;

        let acceleration = match self.level {
            1..=4 => 4,
            5..=9 => 1,
            10..=12 => 1,
            _ => 1,
        };

        let mut input = Vec::new();
        reader.read_to_end(&mut input)?;
        let max_dst_size = input.len() + (input.len() / 255) + 16;
        let mut dst = vec![0u8; max_dst_size];
        let compressed_size = compress(&input, &mut dst, acceleration)
            .map_err(|e| anyhow::anyhow!("LZ4 compression failed: {}", e))?;
        dst.truncate(compressed_size);
        writer.write_all(&dst)?;
        Ok(input.len() as u64)
    }

    #[cfg(not(feature = "lz4"))]
    fn compress_lz4_stream<R: Read, W: Write>(&self, _reader: R, _writer: W) -> Result<u64> {
        anyhow::bail!("lz4 feature not enabled")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_algorithm_extension() {
        assert_eq!(Algorithm::Zstd.extension(), "zst");
        assert_eq!(Algorithm::Gzip.extension(), "gz");
        assert_eq!(Algorithm::Xz.extension(), "xz");
        assert_eq!(Algorithm::Lz4.extension(), "lz4");
        assert_eq!(Algorithm::None.extension(), "");
    }

    #[test]
    fn test_algorithm_from_extension() {
        assert_eq!(Algorithm::from_extension("zst"), Some(Algorithm::Zstd));
        assert_eq!(Algorithm::from_extension("gz"), Some(Algorithm::Gzip));
        assert_eq!(Algorithm::from_extension("xz"), Some(Algorithm::Xz));
        assert_eq!(Algorithm::from_extension("lz4"), Some(Algorithm::Lz4));
        assert_eq!(Algorithm::from_extension("unknown"), None);
    }

    #[test]
    fn test_compress_decompress() {
        let data = b"Hello, World! This is test data for compression.";
        
        // Test with available algorithms
        for algo in [Algorithm::Zstd, Algorithm::Gzip, Algorithm::Xz, Algorithm::Lz4, Algorithm::None] {
            if !algo.is_available() {
                continue;
            }
            let compressor = Compressor::new(algo);
            let compressed = compressor.compress(data).unwrap();
            let decompressed = compressor.decompress(&compressed).unwrap();
            assert_eq!(decompressed, data, "Algorithm {:?} failed round-trip", algo);
        }
    }
}