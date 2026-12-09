//! XCursor parser utilities

use a11y_core::Result;
use crate::types::CursorInfo;
use std::path::Path;

/// Parse XCursor file
pub fn parse_xcursor_file(path: &Path) -> Result<Vec<CursorFrame>> {
    let data = std::fs::read(path)?;
    parse_xcursor_data(&data)
}

/// XCursor frame
#[derive(Debug, Clone)]
pub struct CursorFrame {
    pub width: u32,
    pub height: u32,
    pub hotspot_x: u32,
    pub hotspot_y: u32,
    pub delay: u32,
    pub pixels_rgba: Vec<u8>,
}

/// Parse XCursor data
fn parse_xcursor_data(data: &[u8]) -> Result<Vec<CursorFrame>> {
    if data.len() < 16 {
        return Err(a11y_core::A11yError::Internal("XCursor file too small".to_string()));
    }

    // Read header
    let magic = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    if magic != 0x72756358 { // "Xcur" in little endian
        return Err(a11y_core::A11yError::Internal("Invalid XCursor magic".to_string()));
    }

    let header_size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let version = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
    let ntoc = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);

    if version != 1 {
        return Err(a11y_core::A11yError::Internal(format!("Unsupported XCursor version: {}", version)));
    }

    let mut frames = Vec::new();
    let mut offset = 16;

    // Read TOC
    for _ in 0..ntoc {
        if offset + 16 > data.len() {
            break;
        }
        
        let _type = u32::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3]]);
        let _subtype = u32::from_le_bytes([data[offset+4], data[offset+5], data[offset+6], data[offset+7]]);
        let pos = u32::from_le_bytes([data[offset+8], data[offset+9], data[offset+10], data[offset+11]]);
        let _size = u32::from_le_bytes([data[offset+12], data[offset+13], data[offset+14], data[offset+15]]);
        
        offset += 16;
        
        // Read chunk at position
        if pos as usize < data.len() {
            if let Ok(frame) = parse_chunk(&data[pos as usize..]) {
                frames.push(frame);
            }
        }
    }

    Ok(frames)
}

fn parse_chunk(data: &[u8]) -> Result<CursorFrame> {
    if data.len() < 24 {
        return Err(a11y_core::A11yError::Internal("Chunk too small".to_string()));
    }

    let chunk_type = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let _chunk_subtype = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let chunk_version = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
    let width = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
    let height = u32::from_le_bytes([data[16], data[17], data[18], data[19]]);
    let hotspot_x = u32::from_le_bytes([data[20], data[21], data[22], data[23]]);
    let hotspot_y = u32::from_le_bytes([data[24], data[25], data[26], data[27]]);
    let delay = if data.len() >= 32 {
        u32::from_le_bytes([data[28], data[29], data[30], data[31]])
    } else {
        0
    };

    if chunk_type != 0xFFFD0002 { // Image chunk
        return Err(a11y_core::A11yError::Internal("Not an image chunk".to_string()));
    }

    if chunk_version != 1 {
        return Err(a11y_core::A11yError::Internal("Unsupported chunk version".to_string()));
    }

    let pixel_data_start = 32;
    let expected_size = (width * height * 4) as usize;
    
    if data.len() < pixel_data_start + expected_size {
        return Err(a11y_core::A11yError::Internal("Incomplete pixel data".to_string()));
    }

    let pixels_rgba = data[pixel_data_start..pixel_data_start + expected_size].to_vec();

    Ok(CursorFrame {
        width,
        height,
        hotspot_x,
        hotspot_y,
        delay,
        pixels_rgba,
    })
}

/// Write XCursor file
pub fn write_xcursor_file(path: &Path, frames: &[CursorFrame]) -> Result<()> {
    // Simplified writer - in reality would need proper format
    let mut data = Vec::new();
    
    // Header
    data.extend_from_slice(&0x72756358u32.to_le_bytes()); // "Xcur"
    data.extend_from_slice(&16u32.to_le_bytes()); // Header size
    data.extend_from_slice(&1u32.to_le_bytes()); // Version
    data.extend_from_slice(&(frames.len() as u32).to_le_bytes()); // NTOC
    
    // TOC (simplified)
    for (i, frame) in frames.iter().enumerate() {
        data.extend_from_slice(&0xFFFD0002u32.to_le_bytes()); // Type: Image
        data.extend_from_slice(&(i as u32).to_le_bytes()); // Subtype
        data.extend_from_slice(&(32 + i * 16) as u32.to_le_bytes()); // Position (approximate)
        let chunk_size = 32 + (frame.width * frame.height * 4) as u32;
        data.extend_from_slice(&chunk_size.to_le_bytes());
    }
    
    // Chunks
    for frame in frames {
        data.extend_from_slice(&0xFFFD0002u32.to_le_bytes()); // Type: Image
        data.extend_from_slice(&0u32.to_le_bytes()); // Subtype
        data.extend_from_slice(&1u32.to_le_bytes()); // Version
        data.extend_from_slice(&frame.width.to_le_bytes());
        data.extend_from_slice(&frame.height.to_le_bytes());
        data.extend_from_slice(&frame.hotspot_x.to_le_bytes());
        data.extend_from_slice(&frame.hotspot_y.to_le_bytes());
        data.extend_from_slice(&frame.delay.to_le_bytes());
        data.extend_from_slice(&frame.pixels_rgba);
    }
    
    std::fs::write(path, data)?;
    Ok(())
}