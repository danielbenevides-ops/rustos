//! Compression backends for initramfs

use std::{
    fs::File,
    io::{self, Write, BufWriter},
    path::Path,
};
use crate::{CompressionAlgorithm, Error, Result};

pub struct Compressor {
    inner: Box<dyn Write + Send>,
    algorithm: CompressionAlgorithm,
}

impl Compressor {
    pub fn new(algorithm: CompressionAlgorithm, level: Option<i32>, output: File) -> Result<Self> {
        let writer: Box<dyn Write + Send> = match algorithm {
            CompressionAlgorithm::Gzip => {
                use flate2::write::GzEncoder;
                use flate2::Compression;
                let level = level.unwrap_or(6).clamp(1, 9) as u32;
                Box::new(GzEncoder::new(BufWriter::new(output), Compression::new(level)))
            }
            CompressionAlgorithm::Xz => {
                use xz2::write::XzEncoder;
                let level = level.unwrap_or(6).clamp(1, 9) as u32;
                Box::new(XzEncoder::new(BufWriter::new(output), level))
            }
            CompressionAlgorithm::Zstd => {
                use zstd::stream::write::Encoder;
                let level = level.unwrap_or(3).clamp(1, 22) as i32;
                let encoder = Encoder::new(BufWriter::new(output), level)
                    .map_err(|e| Error::Compression(format!("Zstd encoder error: {}", e)))?;
                Box::new(encoder.auto_finish())
            }
            CompressionAlgorithm::Lz4 => {
                // lz4_flex v0.7 has private frame module, use block API with framing manually
                // For now, fall back to gzip
                use flate2::write::GzEncoder;
                use flate2::Compression;
                tracing::warn!("LZ4 not available in lz4_flex v0.7, falling back to gzip");
                Box::new(GzEncoder::new(BufWriter::new(output), Compression::default()))
            }
            CompressionAlgorithm::Lzo => {
                // LZO not available in pure Rust, fall back to gzip
                use flate2::write::GzEncoder;
                use flate2::Compression;
                tracing::warn!("LZO not available, falling back to gzip");
                Box::new(GzEncoder::new(BufWriter::new(output), Compression::default()))
            }
            CompressionAlgorithm::Lzma => {
                // LZMA not available in pure Rust, fall back to xz
                use xz2::write::XzEncoder;
                tracing::warn!("LZMA not available, falling back to xz");
                Box::new(XzEncoder::new(BufWriter::new(output), 6))
            }
            CompressionAlgorithm::Bzip2 => {
                // bzip2 not in workspace, fall back to gzip
                use flate2::write::GzEncoder;
                use flate2::Compression;
                tracing::warn!("Bzip2 not available, falling back to gzip");
                Box::new(GzEncoder::new(BufWriter::new(output), Compression::default()))
            }
            CompressionAlgorithm::Cat => {
                Box::new(BufWriter::new(output))
            }
        };

        Ok(Self {
            inner: writer,
            algorithm,
        })
    }

    pub fn finish(mut self) -> Result<()> {
        self.inner.flush()?;
        // For some compressors, we need to call finish explicitly
        match self.algorithm {
            CompressionAlgorithm::Zstd => {
                // zstd auto_finish handles this
            }
            CompressionAlgorithm::Gzip => {
                // flate2 handles this on drop
            }
            CompressionAlgorithm::Xz => {
                // xz2 handles this on drop
            }
            CompressionAlgorithm::Lz4 => {
                // lz4_flex handles this on drop
            }
            _ => {}
        }
        Ok(())
    }
}

impl Write for Compressor {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Decompressor for reading initramfs
pub struct Decompressor {
    inner: Box<dyn io::Read + Send>,
}

impl Decompressor {
    pub fn new(algorithm: CompressionAlgorithm, input: File) -> Result<Self> {
        let reader: Box<dyn io::Read + Send> = match algorithm {
            CompressionAlgorithm::Gzip => {
                use flate2::read::GzDecoder;
                Box::new(GzDecoder::new(input))
            }
            CompressionAlgorithm::Xz => {
                use xz2::read::XzDecoder;
                Box::new(XzDecoder::new(input))
            }
            CompressionAlgorithm::Zstd => {
                use zstd::stream::read::Decoder;
                Box::new(Decoder::new(input).map_err(|e| Error::Compression(format!("Zstd decoder error: {}", e)))?)
            }
            CompressionAlgorithm::Lz4 => {
                // lz4_flex v0.7 has private frame module, fall back to gzip
                use flate2::read::GzDecoder;
                tracing::warn!("LZ4 not available in lz4_flex v0.7, falling back to gzip");
                Box::new(GzDecoder::new(input))
            }
            CompressionAlgorithm::Cat => {
                Box::new(input)
            }
            _ => {
                return Err(Error::Compression(format!("Unsupported decompression algorithm: {:?}", algorithm)));
            }
        };

        Ok(Self { inner: reader })
    }
}

impl io::Read for Decompressor {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

/// Detect compression algorithm from file extension
pub fn detect_compression(path: &Path) -> CompressionAlgorithm {
    let ext = path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "gz" | "gzip" => CompressionAlgorithm::Gzip,
        "xz" => CompressionAlgorithm::Xz,
        "zst" | "zstd" => CompressionAlgorithm::Zstd,
        "lz4" => CompressionAlgorithm::Lz4,
        "lzo" => CompressionAlgorithm::Lzo,
        "lzma" => CompressionAlgorithm::Lzma,
        "bz2" | "bzip2" => CompressionAlgorithm::Bzip2,
        "cpio" => CompressionAlgorithm::Cat,
        _ => CompressionAlgorithm::Gzip, // default
    }
}

/// Compress data in memory
pub fn compress_data(data: &[u8], algorithm: CompressionAlgorithm, level: Option<i32>) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    {
        let mut compressor = match algorithm {
            CompressionAlgorithm::Gzip => {
                use flate2::write::GzEncoder;
                use flate2::Compression;
                let level = level.unwrap_or(6).clamp(1, 9) as u32;
                Box::new(GzEncoder::new(&mut output, Compression::new(level))) as Box<dyn Write>
            }
            CompressionAlgorithm::Xz => {
                use xz2::write::XzEncoder;
                let level = level.unwrap_or(6).clamp(1, 9) as u32;
                Box::new(XzEncoder::new(&mut output, level)) as Box<dyn Write>
            }
            CompressionAlgorithm::Zstd => {
                use zstd::stream::write::Encoder;
                let level = level.unwrap_or(3).clamp(1, 22) as i32;
                let encoder = Encoder::new(&mut output, level)
                    .map_err(|e| Error::Compression(format!("Zstd encoder error: {}", e)))?;
                Box::new(encoder.auto_finish()) as Box<dyn Write>
            }
            CompressionAlgorithm::Lz4 => {
                use flate2::write::GzEncoder;
                use flate2::Compression;
                tracing::warn!("LZ4 not available in lz4_flex v0.7, falling back to gzip");
                Box::new(GzEncoder::new(&mut output, Compression::default())) as Box<dyn Write>
            }
            CompressionAlgorithm::Cat => {
                Box::new(&mut output) as Box<dyn Write>
            }
            _ => {
                return Err(Error::Compression(format!("Unsupported compression algorithm: {:?}", algorithm)));
            }
        };
        compressor.write_all(data)?;
    }
    Ok(output)
}

/// Decompress data in memory
pub fn decompress_data(data: &[u8], algorithm: CompressionAlgorithm) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    {
        let mut decompressor: Box<dyn io::Read> = match algorithm {
            CompressionAlgorithm::Gzip => {
                use flate2::read::GzDecoder;
                Box::new(GzDecoder::new(data))
            }
            CompressionAlgorithm::Xz => {
                use xz2::read::XzDecoder;
                Box::new(XzDecoder::new(data))
            }
            CompressionAlgorithm::Zstd => {
                use zstd::stream::read::Decoder;
                Box::new(Decoder::new(data).map_err(|e| Error::Compression(format!("Zstd decoder error: {}", e)))?)
            }
            CompressionAlgorithm::Lz4 => {
                use flate2::read::GzDecoder;
                tracing::warn!("LZ4 not available in lz4_flex v0.7, falling back to gzip");
                Box::new(GzDecoder::new(data))
            }
            CompressionAlgorithm::Cat => {
                Box::new(data)
            }
            _ => {
                return Err(Error::Compression(format!("Unsupported decompression algorithm: {:?}", algorithm)));
            }
        };
        io::copy(&mut decompressor, &mut output)?;
    }
    Ok(output)
}