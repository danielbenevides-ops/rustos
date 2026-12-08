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
            encoder.multithread(self.threads)?;
        }
        
        if let Some(dict) = &self.dictionary {
            encoder.set_dict(dict)?;
        }
        
        encoder.set_checksum(self.checksum)?;
        encoder.set_content_size(self.content_size)?;
        
        encoder.write_all(data)?;
        encoder.finish()?.flush()
            .map_err(|e| Error::Compression(e.to_string()))
    }

    /// Decompress with Zstandard
    fn decompress_zstd(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut decoder = ZstdDecoder::new(data)?;
        
        if let Some(dict) = &self.dictionary {
            decoder.set_dict(dict)?;
        }
        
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

/// Streaming compressor
pub struct StreamingCompressor {
    compression: Compression,
    encoder: Option<Box<dyn Write + Send>>,
    buffer: Vec<u8>,
}

impl StreamingCompressor {
    /// Create new streaming compressor
    pub fn new(compression: Compression) -> Result<Self> {
        Ok(Self {
            compression,
            encoder: None,
            buffer: Vec::new(),
        })
    }

    /// Initialize encoder
    pub fn init(&mut self) -> Result<()> {
        self.encoder = Some(match self.compression.algorithm {
            CompressionAlgorithm::None => Box::new(std::io::sink()),
            CompressionAlgorithm::Zstd => {
                let encoder = ZstdEncoder::new(Vec::new(), self.compression.level.value() as i32)?;
                Box::new(encoder)
            }
            CompressionAlgorithm::Lz4 => {
                let encoder = Lz4EncoderBuilder::new()
                    .level(self.compression.level.value())
                    .build(Vec::new())
                    .map_err(|e| Error::Compression(e.to_string()))?;
                Box::new(encoder)
            }
            CompressionAlgorithm::Gzip => {
                Box::new(GzEncoder::new(Vec::new(), GzCompression::new(self.compression.level.value())))
            }
            CompressionAlgorithm::Bzip2 => {
                Box::new(BzEncoder::new(Vec::new(), BzCompression::new(self.compression.level.value())))
            }
            _ => return Err(Error::Unsupported("Algorithm not supported for streaming".into())),
        });
        Ok(())
    }

    /// Write data
    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        if let Some(encoder) = &mut self.encoder {
            encoder.write_all(data)
                .map_err(|e| Error::Compression(e.to_string()))?;
        } else {
            self.buffer.extend_from_slice(data);
        }
        Ok(())
    }

    /// Finish and get compressed data
    pub fn finish(mut self) -> Result<Vec<u8>> {
        if let Some(mut encoder) = self.encoder.take() {
            encoder.flush()
                .map_err(|e| Error::Compression(e.to_string()))?;
            
            // Get the underlying buffer
            match self.compression.algorithm {
                CompressionAlgorithm::Zstd => {
                    let encoder = encoder.downcast::<ZstdEncoder<Vec<u8>>>()
                        .map_err(|_| Error::Compression("Failed to downcast".into()))?;
                    Ok(encoder.finish()?)
                }
                CompressionAlgorithm::Lz4 => {
                    let encoder = encoder.downcast::<lz4::Encoder<Vec<u8>>>()
                        .map_err(|_| Error::Compression("Failed to downcast".into()))?;
                    let (output, result) = encoder.finish();
                    result.map_err(|e| Error::Compression(e.to_string()))?;
                    Ok(output)
                }
                CompressionAlgorithm::Gzip => {
                    let encoder = encoder.downcast::<GzEncoder<Vec<u8>>>()
                        .map_err(|_| Error::Compression("Failed to downcast".into()))?;
                    Ok(encoder.finish()?)
                }
                CompressionAlgorithm::Bzip2 => {
                    let encoder = encoder.downcast::<BzEncoder<Vec<u8>>>()
                        .map_err(|_| Error::Compression("Failed to downcast".into()))?;
                    Ok(encoder.finish()?)
                }
                _ => Ok(self.buffer),
            }
        } else {
            Ok(self.buffer)
        }
    }
}

/// Streaming decompressor
pub struct StreamingDecompressor {
    compression: Compression,
    decoder: Option<Box<dyn Read + Send>>,
}

impl StreamingDecompressor {
    /// Create new streaming decompressor
    pub fn new(compression: Compression) -> Self {
        Self {
            compression,
            decoder: None,
        }
    }

    /// Initialize decoder with data
    pub fn init(&mut self, data: Vec<u8>) -> Result<()> {
        self.decoder = Some(match self.compression.algorithm {
            CompressionAlgorithm::None => Box::new(std::io::Cursor::new(data)),
            CompressionAlgorithm::Zstd => {
                Box::new(ZstdDecoder::new(data)?)
            }
            CompressionAlgorithm::Lz4 => {
                Box::new(Lz4Decoder::new(data)?)
            }
            CompressionAlgorithm::Gzip => {
                Box::new(GzDecoder::new(data))
            }
            CompressionAlgorithm::Bzip2 => {
                Box::new(BzDecoder::new(data))
            }
            _ => return Err(Error::Unsupported("Algorithm not supported for streaming".into())),
        });
        Ok(())
    }

    /// Read decompressed data
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        if let Some(decoder) = &mut self.decoder {
            decoder.read(buf)
                .map_err(|e| Error::Decompression(e.to_string()))
        } else {
            Err(Error::Decompression("Decoder not initialized".into()))
        }
    }

    /// Read all remaining data
    pub fn read_all(mut self) -> Result<Vec<u8>> {
        let mut output = Vec::new();
        let mut buf = vec![0u8; 8192];
        loop {
            let n = self.read(&mut buf)?;
            if n == 0 { break; }
            output.extend_from_slice(&buf[..n]);
        }
        Ok(output)
    }
}