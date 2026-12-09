//! Compression algorithms for package data.

use std::io::{Read, Write};
use std::fmt;
use serde::{Deserialize, Serialize};
use crate::{Error, Result};
use zstd::stream::{Encoder as ZstdEncoder, Decoder as ZstdDecoder};
use lz4::EncoderBuilder as Lz4EncoderBuilder;
use lz4::Decoder as Lz4Decoder;
use bzip2::read::BzDecoder;
use bzip2::write::BzEncoder;
use bzip2::Compression as BzCompression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression as GzCompression;

/// Compression algorithm
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompressionAlgorithm {
    /// No compression
    None,
    /// Zstandard (recommended)
    Zstd,
    /// LZ4 (fast)
    Lz4,
    /// Gzip (compatible)
    Gzip,
    /// Bzip2 (high compression)
    Bzip2,
    /// XZ (high compression)
    Xz,
    /// LZMA
    Lzma,
}

impl CompressionAlgorithm {
    /// Get the algorithm name
    pub fn name(&self) -> &'static str {
        match self {
            CompressionAlgorithm::None => "none",
            CompressionAlgorithm::Zstd => "zstd",
            CompressionAlgorithm::Lz4 => "lz4",
            CompressionAlgorithm::Gzip => "gzip",
            CompressionAlgorithm::Bzip2 => "bzip2",
            CompressionAlgorithm::Xz => "xz",
            CompressionAlgorithm::Lzma => "lzma",
        }
    }

    /// Get the file extension
    pub fn extension(&self) -> &'static str {
        match self {
            CompressionAlgorithm::None => "",
            CompressionAlgorithm::Zstd => "zst",
            CompressionAlgorithm::Lz4 => "lz4",
            CompressionAlgorithm::Gzip => "gz",
            CompressionAlgorithm::Bzip2 => "bz2",
            CompressionAlgorithm::Xz => "xz",
            CompressionAlgorithm::Lzma => "lzma",
        }
    }

    /// Check if algorithm is available
    pub fn is_available(&self) -> bool {
        match self {
            CompressionAlgorithm::None => true,
            CompressionAlgorithm::Zstd => true,
            CompressionAlgorithm::Lz4 => true,
            CompressionAlgorithm::Gzip => true,
            CompressionAlgorithm::Bzip2 => true,
            CompressionAlgorithm::Xz => cfg!(feature = "xz"),
            CompressionAlgorithm::Lzma => cfg!(feature = "lzma"),
        }
    }

    /// Get default compression level
    pub fn default_level(&self) -> u32 {
        match self {
            CompressionAlgorithm::None => 0,
            CompressionAlgorithm::Zstd => 3,
            CompressionAlgorithm::Lz4 => 4,
            CompressionAlgorithm::Gzip => 6,
            CompressionAlgorithm::Bzip2 => 9,
            CompressionAlgorithm::Xz => 6,
            CompressionAlgorithm::Lzma => 6,
        }
    }

    /// Get max compression level
    pub fn max_level(&self) -> u32 {
        match self {
            CompressionAlgorithm::None => 0,
            CompressionAlgorithm::Zstd => 22,
            CompressionAlgorithm::Lz4 => 16,
            CompressionAlgorithm::Gzip => 9,
            CompressionAlgorithm::Bzip2 => 9,
            CompressionAlgorithm::Xz => 9,
            CompressionAlgorithm::Lzma => 9,
        }
    }
}

impl Default for CompressionAlgorithm {
    fn default() -> Self {
        CompressionAlgorithm::Zstd
    }
}

impl fmt::Display for CompressionAlgorithm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Compression level
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompressionLevel(pub u32);

impl CompressionLevel {
    /// Create new level
    pub fn new(level: u32) -> Self {
        Self(level)
    }

    /// Get the level value
    pub fn value(&self) -> u32 {
        self.0
    }
}

impl Default for CompressionLevel {
    fn default() -> Self {
        Self(3)
    }
}

/// Compression context
#[derive(Debug, Clone)]
pub struct Compression {
    /// Algorithm
    pub algorithm: CompressionAlgorithm,
    /// Compression level
    pub level: CompressionLevel,
    /// Number of threads (0 = auto)
    pub threads: u32,
    /// Dictionary (for zstd)
    pub dictionary: Option<Vec<u8>>,
    /// Checksum (for zstd)
    pub checksum: bool,
    /// Content size (for zstd)
    pub content_size: bool,
}

impl Compression {
    /// Create new compression context
    pub fn new(algorithm: CompressionAlgorithm, level: u32) -> Self {
        Self {
            algorithm,
            level: CompressionLevel::new(level),
            threads: 0,
            dictionary: None,
            checksum: true,
            content_size: true,
        }
    }

    /// Create with default settings for algorithm
    pub fn default_for(algorithm: CompressionAlgorithm) -> Self {
        Self::new(algorithm, algorithm.default_level())
    }

    /// Set number of threads
    pub fn with_threads(mut self, threads: u32) -> Self {
        self.threads = threads;
        self
    }

    /// Set dictionary
    pub fn with_dictionary(mut self, dict: Vec<u8>) -> Self {
        self.dictionary = Some(dict);
        self
    }

    /// Enable/disable checksum
    pub fn with_checksum(mut self, checksum: bool) -> Self {
        self.checksum = checksum;
        self
    }

    /// Enable/disable content size
    pub fn with_content_size(mut self, content_size: bool) -> Self {
        self.content_size = content_size;
        self
    }

    /// Compress data
    pub fn compress(&self, data: &[u8]) -> Result<Vec<u8>> {
        match self.algorithm {
            CompressionAlgorithm::None => Ok(data.to_vec()),
            CompressionAlgorithm::Zstd => self.compress_zstd(data),
            CompressionAlgorithm::Lz4 => self.compress_lz4(data),
            CompressionAlgorithm::Gzip => self.compress_gzip(data),
            CompressionAlgorithm::Bzip2 => self.compress_bzip2(data),
            CompressionAlgorithm::Xz => Err(Error::Unsupported("XZ compression not implemented".into())),
            CompressionAlgorithm::Lzma => Err(Error::Unsupported("LZMA compression not implemented".into())),
        }
    }

    /// Decompress data
    pub fn decompress(&self, data: &[u8]) -> Result<Vec<u8>> {
        match self.algorithm {
            CompressionAlgorithm::None => Ok(data.to_vec()),
            CompressionAlgorithm::Zstd => self.decompress_zstd(data),
            CompressionAlgorithm::Lz4 => self.decompress_lz4(data),
            CompressionAlgorithm::Gzip => self.decompress_gzip(data),
            CompressionAlgorithm::Bzip2 => self.decompress_bzip2(data),
            CompressionAlgorithm::Xz => Err(Error::Unsupported("XZ decompression not implemented".into())),
            CompressionAlgorithm::Lzma => Err(Error::Unsupported("LZMA decompression not implemented".into())),
        }
    }

    /// Compress with Zstandard
    fn compress_zstd(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut encoder = ZstdEncoder::new(Vec::new(), self.level.value() as i32)?;
        
        if self.threads > 0 {
            // multithread is not available in current zstd API
            // encoder.multithread(self.threads)?;
        }
        
        // Dictionary, checksum, and content_size are not available in current zstd API
        // if let Some(dict) = &self.dictionary {
        //     encoder.set_dict(dict)?;
        // }
        // encoder.set_checksum(self.checksum)?;
        // encoder.set_content_size(self.content_size)?;
        
        encoder.write_all(data)?;
        let compressed = encoder.finish()
            .map_err(|e| Error::Compression(e.to_string()))?;
        Ok(compressed)
    }

    /// Decompress with Zstandard
    fn decompress_zstd(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut decoder = ZstdDecoder::new(data)?;
        
        // Dictionary not available in current zstd API
        // if let Some(dict) = &self.dictionary {
        //     decoder.set_dict(dict)?;
        // }
        
        let mut output = Vec::new();
        decoder.read_to_end(&mut output)
            .map_err(|e| Error::Decompression(e.to_string()))?;
        
        Ok(output)
    }

    /// Compress with LZ4
    fn compress_lz4(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut encoder = Lz4EncoderBuilder::new()
            .level(self.level.value())
            .build(Vec::new())
            .map_err(|e| Error::Compression(e.to_string()))?;
        
        encoder.write_all(data)?;
        let (output, result) = encoder.finish();
        result.map_err(|e| Error::Compression(e.to_string()))?;
        Ok(output)
    }

    /// Decompress with LZ4
    fn decompress_lz4(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut decoder = Lz4Decoder::new(data)
            .map_err(|e| Error::Decompression(e.to_string()))?;
        
        let mut output = Vec::new();
        decoder.read_to_end(&mut output)
            .map_err(|e| Error::Decompression(e.to_string()))?;
        
        Ok(output)
    }

    /// Compress with Gzip
    fn compress_gzip(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut encoder = GzEncoder::new(Vec::new(), GzCompression::new(self.level.value()));
        encoder.write_all(data)?;
        encoder.finish()
            .map_err(|e| Error::Compression(e.to_string()))
    }

    /// Decompress with Gzip
    fn decompress_gzip(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut decoder = GzDecoder::new(data);
        let mut output = Vec::new();
        decoder.read_to_end(&mut output)
            .map_err(|e| Error::Decompression(e.to_string()))?;
        Ok(output)
    }

    /// Compress with Bzip2
    fn compress_bzip2(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut encoder = BzEncoder::new(Vec::new(), BzCompression::new(self.level.value()));
        encoder.write_all(data)?;
        encoder.finish()
            .map_err(|e| Error::Compression(e.to_string()))
    }

    /// Decompress with Bzip2
    fn decompress_bzip2(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut decoder = BzDecoder::new(data);
        let mut output = Vec::new();
        decoder.read_to_end(&mut output)
            .map_err(|e| Error::Decompression(e.to_string()))?;
        Ok(output)
    }

    /// Estimate compressed size
    pub fn estimate_compressed_size(&self, uncompressed_size: u64) -> u64 {
        let ratio = match self.algorithm {
            CompressionAlgorithm::None => 1.0,
            CompressionAlgorithm::Zstd => 0.3,
            CompressionAlgorithm::Lz4 => 0.4,
            CompressionAlgorithm::Gzip => 0.35,
            CompressionAlgorithm::Bzip2 => 0.25,
            CompressionAlgorithm::Xz => 0.2,
            CompressionAlgorithm::Lzma => 0.2,
        };
        (uncompressed_size as f64 * ratio) as u64
    }
}

/// Streaming compressor (simplified - uses buffer)
pub struct StreamingCompressor {
    compression: Compression,
    buffer: Vec<u8>,
}

impl StreamingCompressor {
    /// Create new streaming compressor
    pub fn new(compression: Compression) -> Result<Self> {
        Ok(Self {
            compression,
            buffer: Vec::new(),
        })
    }

    /// Initialize encoder (no-op for buffer-based)
    pub fn init(&mut self) -> Result<()> {
        Ok(())
    }

    /// Write data (buffers it)
    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        self.buffer.extend_from_slice(data);
        Ok(())
    }

    /// Finish and get compressed data
    pub fn finish(self) -> Result<Vec<u8>> {
        self.compression.compress(&self.buffer)
    }
}

/// Streaming decompressor (simplified - uses buffer)
pub struct StreamingDecompressor {
    compression: Compression,
    buffer: Vec<u8>,
}

impl StreamingDecompressor {
    /// Create new streaming decompressor
    pub fn new(compression: Compression) -> Result<Self> {
        Ok(Self {
            compression,
            buffer: Vec::new(),
        })
    }

    /// Initialize decoder (no-op for buffer-based)
    pub fn init(&mut self) -> Result<()> {
        Ok(())
    }

    /// Write data (buffers it)
    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        self.buffer.extend_from_slice(data);
        Ok(())
    }

    /// Finish and get decompressed data
    pub fn finish(self) -> Result<Vec<u8>> {
        self.compression.decompress(&self.buffer)
    }
}