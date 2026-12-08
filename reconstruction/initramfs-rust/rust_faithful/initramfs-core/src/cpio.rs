//! CPIO archive creation and manipulation

use std::{
    fs,
    io::{self, Read, Write, Seek, SeekFrom},
    path::{Path, PathBuf},
    collections::HashMap,
};
use walkdir::WalkDir;

use crate::{Config, Error, Result, InstallItem, InstallSource};

#[derive(Debug, Clone)]
pub struct CpioEntry {
    pub path: PathBuf,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub mtime: u64,
    pub size: u64,
    pub data: Option<Vec<u8>>,
    pub link_target: Option<PathBuf>,
    pub file_type: CpioFileType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpioFileType {
    Regular,
    Directory,
    Symlink,
    CharacterDevice,
    BlockDevice,
    Fifo,
    Socket,
}

impl CpioEntry {
    pub fn new(path: PathBuf, file_type: CpioFileType) -> Self {
        Self {
            path,
            mode: 0o644,
            uid: 0,
            gid: 0,
            mtime: 0,
            size: 0,
            data: None,
            link_target: None,
            file_type,
        }
    }

    pub fn from_fs(path: &Path, root: &Path) -> Result<Self> {
        let metadata = fs::symlink_metadata(path)?;
        let relative = path.strip_prefix(root).unwrap_or(path);

        let file_type = if metadata.file_type().is_dir() {
            CpioFileType::Directory
        } else if metadata.file_type().is_symlink() {
            CpioFileType::Symlink
        } else if metadata.file_type().is_file() {
            CpioFileType::Regular
        } else {
            return Err(Error::Cpio("Unsupported file type".to_string()));
        };

        let mut entry = Self::new(relative.to_path_buf(), file_type);

        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            entry.mode = metadata.mode();
            entry.uid = metadata.uid();
            entry.gid = metadata.gid();
            entry.mtime = metadata.mtime() as u64;
        }

        #[cfg(windows)]
        {
            entry.mode = if metadata.is_dir() { 0o755 } else { 0o644 };
            entry.mtime = metadata.modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
        }

        match file_type {
            CpioFileType::Regular => {
                entry.size = metadata.len();
                entry.data = Some(fs::read(path)?);
            }
            CpioFileType::Symlink => {
                entry.link_target = Some(fs::read_link(path)?);
                entry.size = entry.link_target.as_ref().map(|p| p.to_string_lossy().len() as u64).unwrap_or(0);
            }
            CpioFileType::Directory => {
                entry.mode |= 0o111; // Ensure execute bit for directories
            }
            _ => {}
        }

        Ok(entry)
    }

    pub fn from_install_item(item: &InstallItem, root: &Path) -> Result<Self> {
        match &item.source {
            InstallSource::Host(src) | InstallSource::Module(src) | 
            InstallSource::Firmware(src) | InstallSource::Binary(src) => {
                Self::from_fs(src, root)
            }
            InstallSource::Generated(name, content) => {
                let mut entry = Self::new(PathBuf::from(name), CpioFileType::Regular);
                entry.size = content.len() as u64;
                entry.data = Some(content.clone());
                entry.mode = item.mode.unwrap_or(0o644);
                Ok(entry)
            }
            InstallSource::Symlink(target, _link) => {
                let mut entry = Self::new(item.destination.clone(), CpioFileType::Symlink);
                entry.link_target = Some(target.clone());
                entry.size = target.to_string_lossy().len() as u64;
                entry.mode = 0o777;
                Ok(entry)
            }
            InstallSource::Directory(src) => {
                Self::from_fs(src, root)
            }
        }
    }
}

pub struct CpioArchive {
    pub entries: Vec<CpioEntry>,
    reproducible: bool,
}

impl CpioArchive {
    pub fn new(reproducible: bool) -> Self {
        Self {
            entries: Vec::new(),
            reproducible,
        }
    }

    pub fn add_entry(&mut self, entry: CpioEntry) {
        self.entries.push(entry);
    }

    pub fn add_entries(&mut self, entries: Vec<CpioEntry>) {
        self.entries.extend(entries);
    }

    pub fn sort_entries(&mut self) {
        self.entries.sort_by(|a, b| a.path.cmp(&b.path));
    }

    pub fn write<W: Write>(&self, writer: &mut W) -> Result<()> {
        use byteorder::{LittleEndian, WriteBytesExt};

        let mut pos: u64 = 0;

        // Write entries in newc (ASCII) format
        for entry in &self.entries {
            pos += self.write_entry_newc(writer, entry, pos)?;
        }

        // Write trailer
        pos += self.write_trailer_newc(writer, pos)?;

        // Pad to 512-byte boundary
        let padding = (512 - (pos % 512)) % 512;
        writer.write_all(&vec![0u8; padding as usize])?;
        pos += padding;

        Ok(())
    }

    fn write_entry_newc<W: Write>(&self, writer: &mut W, entry: &CpioEntry, pos: u64) -> Result<u64> {
        let path_str = entry.path.to_string_lossy();
        let path_bytes = path_str.as_bytes();

        let link_str = entry.link_target.as_ref()
            .map(|p| p.to_string_lossy())
            .unwrap_or_default();
        let link_bytes = link_str.as_bytes();

        let data = entry.data.as_deref().unwrap_or(&[]);

        let mode = match entry.file_type {
            CpioFileType::Regular => 0o100000 | (entry.mode & 0o7777),
            CpioFileType::Directory => 0o040000 | (entry.mode & 0o7777),
            CpioFileType::Symlink => 0o120000 | (entry.mode & 0o7777),
            CpioFileType::CharacterDevice => 0o020000 | (entry.mode & 0o7777),
            CpioFileType::BlockDevice => 0o060000 | (entry.mode & 0o7777),
            CpioFileType::Fifo => 0o010000 | (entry.mode & 0o7777),
            CpioFileType::Socket => 0o140000 | (entry.mode & 0o7777),
        };

        let mtime = if self.reproducible { 0 } else { entry.mtime };

        // newc header format (ASCII) - 110 bytes total
        // magic(8) ino(8) mode(8) uid(8) gid(8) nlink(8) mtime(8) filesize(8) 
        // devmajor(8) devminor(8) rdevmajor(8) rdevminor(8) namesize(8) check(6)
        let namesize = path_bytes.len() + 1; // +1 for null terminator
        let headersize = 110; // fixed header size for newc
        let filesize = data.len();

        // Write header - 14 fields to make 110 bytes
        write!(writer, "{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:06x}",
            0x070701,       // magic (8 chars)
            0,              // ino (8 chars) - not used
            mode,           // mode (8 chars)
            entry.uid,      // uid (8 chars)
            entry.gid,      // gid (8 chars)
            1,              // nlink (8 chars)
            mtime,          // mtime (8 chars)
            filesize,       // filesize (8 chars)
            0,              // devmajor (8 chars)
            0,              // devminor (8 chars)
            0,              // rdevmajor (8 chars)
            0,              // rdevminor (8 chars)
            namesize,       // namesize (8 chars)
            0               // check (6 chars) - total 110 bytes
        )?;

        // Write path + null
        writer.write_all(path_bytes)?;
        writer.write_all(&[0])?;

        // Pad to 4-byte boundary
        let pad = (4 - ((headersize + namesize) % 4)) % 4;
        writer.write_all(&vec![0u8; pad])?;

        // Write data
        if !data.is_empty() {
            writer.write_all(data)?;

            // Pad data to 4-byte boundary
            let pad = (4 - (filesize % 4)) % 4;
            writer.write_all(&vec![0u8; pad])?;
        }

        // Calculate bytes written
        let written = headersize + namesize + pad + filesize + (4 - (filesize % 4)) % 4;
        Ok(written as u64)
    }

    fn write_trailer_newc<W: Write>(&self, writer: &mut W, pos: u64) -> Result<u64> {
        // TRAILER!!! entry
        let name = b"TRAILER!!!";
        let namesize = name.len() + 1;

        write!(writer, "{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:06x}",
            0x070701, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, namesize, 0
        )?;

        writer.write_all(name)?;
        writer.write_all(&[0])?;

        // Pad to 4-byte boundary
        let pad = (4 - ((110 + namesize) % 4)) % 4;
        writer.write_all(&vec![0u8; pad])?;

        let written = 110 + namesize + pad;
        Ok(written as u64)
    }

    pub fn create_from_directory(root: &Path, reproducible: bool) -> Result<Self> {
        let mut archive = Self::new(reproducible);

        for entry in WalkDir::new(root)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();
            if path == root {
                continue;
            }

            let cpio_entry = CpioEntry::from_fs(path, root)?;
            archive.add_entry(cpio_entry);
        }

        archive.sort_entries();
        Ok(archive)
    }
}

/// Create initramfs from install plan
pub fn create_initramfs(plan: &crate::InstallPlan, config: &Config, output: &Path) -> Result<()> {
    let temp_dir = tempfile::tempdir()?;

    // Execute install plan to temp directory
    let mut installer = crate::install::Installer::new(config.clone());
    installer.plan = (*plan).clone();
    installer.execute(temp_dir.path())?;

    // Create CPIO archive
    let archive = CpioArchive::create_from_directory(temp_dir.path(), config.reproducibility)?;

    // Write to file with compression
    let mut file = fs::File::create(output)?;
    archive.write(&mut file)?;

    Ok(())
}

/// Create initramfs from install plan with compression
pub fn create_initramfs_compressed(
    plan: &crate::InstallPlan,
    config: &Config,
    output: &Path,
    compression: crate::CompressionAlgorithm,
    level: Option<i32>,
) -> Result<()> {
    let temp_dir = tempfile::tempdir()?;

    // Execute install plan to temp directory
    let mut installer = crate::install::Installer::new(config.clone());
    installer.plan = (*plan).clone();
    installer.execute(temp_dir.path())?;

    // Create CPIO archive in memory
    let archive = CpioArchive::create_from_directory(temp_dir.path(), config.reproducibility)?;

    // Write to compressed output
    let file = fs::File::create(output)?;
    let mut compressor = crate::compress::Compressor::new(compression, level, file)?;
    
    archive.write(&mut compressor)?;
    compressor.finish()?;

    Ok(())
}

impl CpioArchive {
    /// Read a CPIO archive from a reader
    pub fn read<R: io::Read>(mut reader: R) -> Result<Self> {
        use byteorder::{LittleEndian, ReadBytesExt};
        use std::io::Cursor;

        let mut entries = Vec::new();
        let mut buffer = Vec::new();
        reader.read_to_end(&mut buffer)?;

        let mut cursor = Cursor::new(buffer);
        
        loop {
            // Read magic
            let magic = cursor.read_u32::<LittleEndian>()?;
            if magic != 0x070701 {
                // Try ASCII format
                cursor.set_position(cursor.position() - 4);
                return Self::read_ascii(&mut cursor);
            }

            let ino = cursor.read_u32::<LittleEndian>()?;
            let mode = cursor.read_u32::<LittleEndian>()?;
            let uid = cursor.read_u32::<LittleEndian>()?;
            let gid = cursor.read_u32::<LittleEndian>()?;
            let nlink = cursor.read_u32::<LittleEndian>()?;
            let mtime = cursor.read_u32::<LittleEndian>()?;
            let filesize = cursor.read_u32::<LittleEndian>()?;
            let devmajor = cursor.read_u32::<LittleEndian>()?;
            let devminor = cursor.read_u32::<LittleEndian>()?;
            let rdevmajor = cursor.read_u32::<LittleEndian>()?;
            let rdevminor = cursor.read_u32::<LittleEndian>()?;
            let namesize = cursor.read_u32::<LittleEndian>()?;
            let check = cursor.read_u32::<LittleEndian>()?;

            // Read name (namesize includes null terminator)
            if namesize == 0 {
                // Invalid CPIO entry, skip
                break;
            }
            let mut name_buf = vec![0u8; namesize as usize];
            cursor.read_exact(&mut name_buf)?;
            let name = String::from_utf8_lossy(&name_buf[..(namesize as usize).saturating_sub(1)]).to_string();
            
            if name == "TRAILER!!!" {
                break;
            }

            // Pad to 4-byte boundary
            let pos = cursor.position();
            let pad = (4 - (pos % 4)) % 4;
            cursor.set_position(pos + pad);

            // Read data
            let mut data = vec![0u8; filesize as usize];
            cursor.read_exact(&mut data)?;

            // Pad data to 4-byte boundary
            let pos = cursor.position();
            let pad = (4 - (pos % 4)) % 4;
            cursor.set_position(pos + pad);

            // Determine file type from mode
            let file_type = match mode & 0o170000 {
                0o100000 => CpioFileType::Regular,
                0o040000 => CpioFileType::Directory,
                0o120000 => CpioFileType::Symlink,
                0o020000 => CpioFileType::CharacterDevice,
                0o060000 => CpioFileType::BlockDevice,
                0o010000 => CpioFileType::Fifo,
                0o140000 => CpioFileType::Socket,
                _ => CpioFileType::Regular,
            };

            let mut entry = CpioEntry::new(PathBuf::from(name), file_type);
            entry.mode = mode & 0o7777;
            entry.uid = uid;
            entry.gid = gid;
            entry.mtime = mtime as u64;
            entry.size = filesize as u64;
            entry.data = Some(data);

            entries.push(entry);
        }

        Ok(Self { entries, reproducible: false })
    }

    fn read_ascii<R: io::Read + io::Seek>(reader: &mut R) -> Result<Self> {
        use byteorder::{LittleEndian, ReadBytesExt};
        use std::io::Cursor;

        let mut entries = Vec::new();
        let mut buffer = Vec::new();
        reader.read_to_end(&mut buffer)?;
        let mut cursor = Cursor::new(buffer);

        loop {
            // Read newc header (110 bytes ASCII hex)
            let mut header = [0u8; 110];
            if cursor.read_exact(&mut header).is_err() {
                break;
            }

            let header_str = String::from_utf8_lossy(&header);
            
            // Parse hex fields
            let magic = u32::from_str_radix(&header_str[0..8], 16).unwrap_or(0);
            if magic != 0x070701 {
                break;
            }

            let ino = u32::from_str_radix(&header_str[8..16], 16).unwrap_or(0);
            let mode = u32::from_str_radix(&header_str[16..24], 16).unwrap_or(0);
            let uid = u32::from_str_radix(&header_str[24..32], 16).unwrap_or(0);
            let gid = u32::from_str_radix(&header_str[32..40], 16).unwrap_or(0);
            let nlink = u32::from_str_radix(&header_str[40..48], 16).unwrap_or(0);
            let mtime = u32::from_str_radix(&header_str[48..56], 16).unwrap_or(0);
            let filesize = u32::from_str_radix(&header_str[56..64], 16).unwrap_or(0);
            let devmajor = u32::from_str_radix(&header_str[64..72], 16).unwrap_or(0);
            let devminor = u32::from_str_radix(&header_str[72..80], 16).unwrap_or(0);
            let rdevmajor = u32::from_str_radix(&header_str[80..88], 16).unwrap_or(0);
            let rdevminor = u32::from_str_radix(&header_str[88..96], 16).unwrap_or(0);
            let namesize = u32::from_str_radix(&header_str[96..104], 16).unwrap_or(0);
            let check = u32::from_str_radix(&header_str[104..110], 16).unwrap_or(0);

            // Read name (namesize includes null terminator)
            if namesize == 0 {
                // Invalid CPIO entry, skip
                break;
            }
            let mut name_buf = vec![0u8; namesize as usize];
            cursor.read_exact(&mut name_buf)?;
            let name = String::from_utf8_lossy(&name_buf[..(namesize as usize).saturating_sub(1)]).to_string();
            
            if name == "TRAILER!!!" {
                break;
            }

            // Pad to 4-byte boundary
            let pos = cursor.position();
            let pad = (4 - (pos % 4)) % 4;
            cursor.set_position(pos + pad);

            // Read data
            let mut data = vec![0u8; filesize as usize];
            cursor.read_exact(&mut data)?;

            // Pad data to 4-byte boundary
            let pos = cursor.position();
            let pad = (4 - (pos % 4)) % 4;
            cursor.set_position(pos + pad);

            // Determine file type from mode
            let file_type = match mode & 0o170000 {
                0o100000 => CpioFileType::Regular,
                0o040000 => CpioFileType::Directory,
                0o120000 => CpioFileType::Symlink,
                0o020000 => CpioFileType::CharacterDevice,
                0o060000 => CpioFileType::BlockDevice,
                0o010000 => CpioFileType::Fifo,
                0o140000 => CpioFileType::Socket,
                _ => CpioFileType::Regular,
            };

            let mut entry = CpioEntry::new(PathBuf::from(name), file_type);
            entry.mode = mode & 0o7777;
            entry.uid = uid;
            entry.gid = gid;
            entry.mtime = mtime as u64;
            entry.size = filesize as u64;
            entry.data = Some(data);

            entries.push(entry);
        }

        Ok(Self { entries, reproducible: false })
    }
}