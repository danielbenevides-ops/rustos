//! Kernel module discovery and dependency resolution

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

use crate::{Error, Result, KernelVersion};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Module {
    pub name: String,
    pub path: PathBuf,
    pub kernel_version: KernelVersion,
    pub dependencies: Vec<String>,
    pub soft_dependencies: Vec<String>,
    pub firmware: Vec<String>,
    pub alias: Vec<String>,
    pub description: Option<String>,
    pub author: Option<String>,
    pub license: Option<String>,
    pub version: Option<String>,
    pub src_version: Option<String>,
    pub is_builtin: bool,
}

impl Module {
    pub fn new(name: String, path: PathBuf, kernel_version: KernelVersion) -> Self {
        Self {
            name,
            path,
            kernel_version,
            dependencies: Vec::new(),
            soft_dependencies: Vec::new(),
            firmware: Vec::new(),
            alias: Vec::new(),
            description: None,
            author: None,
            license: None,
            version: None,
            src_version: None,
            is_builtin: false,
        }
    }

    pub fn from_file(path: &Path, kernel_version: KernelVersion) -> Result<Self> {
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| Error::Module("Invalid module file name".to_string()))?;
        
        // Handle compressed module files (.ko.zst, .ko.xz, .ko.gz, etc.)
        // Extract base name without .ko and compression extension
        let name = if file_name.ends_with(".ko.zst") {
            file_name.strip_suffix(".ko.zst").unwrap()
        } else if file_name.ends_with(".ko.xz") {
            file_name.strip_suffix(".ko.xz").unwrap()
        } else if file_name.ends_with(".ko.gz") {
            file_name.strip_suffix(".ko.gz").unwrap()
        } else if file_name.ends_with(".ko.lz4") {
            file_name.strip_suffix(".ko.lz4").unwrap()
        } else if file_name.ends_with(".ko.zstd") {
            file_name.strip_suffix(".ko.zstd").unwrap()
        } else {
            path.file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| Error::Module("Invalid module file name".to_string()))?
        }.replace('-', "_");

        let mut module = Self::new(name, path.to_path_buf(), kernel_version);
        module.parse_modinfo()?;
        Ok(module)
    }

    fn parse_modinfo(&mut self) -> Result<()> {
        use goblin::elf::Elf;
        use std::fs::File;
        use std::io::Read;

        let mut file = File::open(&self.path)?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;

        // Try to parse as ELF (might fail for compressed modules)
        let elf = match Elf::parse(&buffer) {
            Ok(elf) => elf,
            Err(_) => {
                // Not a valid ELF - likely compressed. Skip modinfo parsing.
                return Ok(());
            }
        };

        for section in &elf.section_headers {
            if let Some(name) = elf.shdr_strtab.get_at(section.sh_name) {
                if name == ".modinfo" {
                    let start = section.sh_offset as usize;
                    let end = start + section.sh_size as usize;
                    if end <= buffer.len() {
                        self.parse_modinfo_section(&buffer[start..end])?;
                    }
                    break;
                }
            }
        }

        Ok(())
    }

    fn parse_modinfo_section(&mut self, data: &[u8]) -> Result<()> {
        let content = String::from_utf8_lossy(data);
        for line in content.split('\0') {
            if let Some((key, value)) = line.split_once('=') {
                match key {
                    "depends" => {
                        self.dependencies = value.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                    }
                    "softdep" => {
                        self.soft_dependencies = value.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                    }
                    "firmware" => {
                        self.firmware = value.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                    }
                    "alias" => {
                        self.alias.push(value.to_string());
                    }
                    "description" => {
                        self.description = Some(value.to_string());
                    }
                    "author" => {
                        self.author = Some(value.to_string());
                    }
                    "license" => {
                        self.license = Some(value.to_string());
                    }
                    "version" => {
                        self.version = Some(value.to_string());
                    }
                    "srcversion" => {
                        self.src_version = Some(value.to_string());
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ModuleDatabase {
    pub modules: HashMap<String, Module>,
    pub by_path: HashMap<PathBuf, String>,
    pub kernel_version: KernelVersion,
    pub module_dir: PathBuf,
    pub modules_dep: HashMap<String, Vec<String>>,
    pub modules_softdep: HashMap<String, Vec<String>>,
    pub modules_alias: HashMap<String, Vec<String>>,
    pub modules_symbols: HashMap<String, Vec<String>>,
    pub modules_builtin: HashSet<String>,
}

impl ModuleDatabase {
    pub fn new(kernel_version: KernelVersion, module_dir: PathBuf) -> Self {
        Self {
            modules: HashMap::new(),
            by_path: HashMap::new(),
            kernel_version,
            module_dir,
            modules_dep: HashMap::new(),
            modules_softdep: HashMap::new(),
            modules_alias: HashMap::new(),
            modules_symbols: HashMap::new(),
            modules_builtin: HashSet::new(),
        }
    }

    pub fn load(module_dir: &Path) -> Result<Self> {
        let kernel_version = KernelVersion::from_path(module_dir)?;
        let module_dir_path = module_dir.to_path_buf();
        let mut db = Self::new(kernel_version, module_dir_path);

        db.load_modules_dep(module_dir)?;
        db.load_modules_softdep(module_dir)?;
        db.load_modules_alias(module_dir)?;
        db.load_modules_symbols(module_dir)?;
        db.load_modules_builtin(module_dir)?;
        db.discover_modules(module_dir)?;

        Ok(db)
    }

    fn load_modules_dep(&mut self, module_dir: &Path) -> Result<()> {
        let dep_file = module_dir.join("modules.dep");
        if !dep_file.exists() {
            // Try binary format
            let dep_bin = module_dir.join("modules.dep.bin");
            if dep_bin.exists() {
                return self.load_modules_dep_bin(&dep_bin);
            }
            return Ok(());
        }

        let content = fs::read_to_string(&dep_file)?;
        for line in content.lines() {
            if let Some((module, deps)) = line.split_once(':') {
                let module = Self::normalize_module_name(module.trim());
                let deps: Vec<String> = deps
                    .split_whitespace()
                    .map(|s| Self::normalize_module_name(s.trim()))
                    .filter(|s| !s.is_empty())
                    .collect();
                self.modules_dep.insert(module, deps);
            }
        }
        Ok(())
    }

    fn normalize_module_name(name: &str) -> String {
        // Extract basename without extension(s)
        // e.g., "kernel/fs/ext4/ext4.ko.zst" -> "ext4"
        let basename = Path::new(name).file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(name);
        
        // Remove known extensions
        let mut result = basename.to_string();
        for ext in [".ko.zst", ".ko.xz", ".ko.gz", ".ko.lz4", ".ko.zstd", ".ko"] {
            if let Some(stripped) = result.strip_suffix(ext) {
                result = stripped.to_string();
                break;
            }
        }
        result.replace('-', "_")
    }

    fn load_modules_dep_bin(&mut self, path: &Path) -> Result<()> {
        // Binary format parsing - simplified for now
        // The binary format is: count (u32), then for each entry: module_name_len (u16), module_name, dep_count (u16), dep_names...
        use byteorder::{LittleEndian, ReadBytesExt};
        use std::io::Cursor;

        let data = fs::read(path)?;
        let mut cursor = Cursor::new(data);

        let count = cursor.read_u32::<LittleEndian>()?;
        for _ in 0..count {
            let name_len = cursor.read_u16::<LittleEndian>()? as usize;
            let mut name_buf = vec![0u8; name_len];
            cursor.read_exact(&mut name_buf)?;
            let module = String::from_utf8(name_buf)?;

            let dep_count = cursor.read_u16::<LittleEndian>()?;
            let mut deps = Vec::new();
            for _ in 0..dep_count {
                let dep_len = cursor.read_u16::<LittleEndian>()? as usize;
                let mut dep_buf = vec![0u8; dep_len];
                cursor.read_exact(&mut dep_buf)?;
                deps.push(String::from_utf8(dep_buf)?);
            }
            self.modules_dep.insert(module, deps);
        }
        Ok(())
    }

    fn load_modules_softdep(&mut self, module_dir: &Path) -> Result<()> {
        let softdep_file = module_dir.join("modules.softdep");
        if !softdep_file.exists() {
            return Ok(());
        }

        let content = fs::read_to_string(&softdep_file)?;
        for line in content.lines() {
            if let Some((module, deps)) = line.split_once(':') {
                let module = Self::normalize_module_name(module.trim());
                let deps: Vec<String> = deps
                    .split_whitespace()
                    .map(|s| Self::normalize_module_name(s.trim()))
                    .filter(|s| !s.is_empty())
                    .collect();
                self.modules_softdep.insert(module, deps);
            }
        }
        Ok(())
    }

    fn load_modules_alias(&mut self, module_dir: &Path) -> Result<()> {
        let alias_file = module_dir.join("modules.alias");
        if !alias_file.exists() {
            let alias_bin = module_dir.join("modules.alias.bin");
            if alias_bin.exists() {
                return self.load_modules_alias_bin(&alias_bin);
            }
            return Ok(());
        }

        let content = fs::read_to_string(&alias_file)?;
        for line in content.lines() {
            if let Some((alias, module)) = line.split_once(' ') {
                let alias = alias.trim().to_string();
                let module = Self::normalize_module_name(module.trim());
                self.modules_alias.entry(alias).or_default().push(module);
            }
        }
        Ok(())
    }

    fn load_modules_alias_bin(&mut self, path: &Path) -> Result<()> {
        use byteorder::{LittleEndian, ReadBytesExt};
        use std::io::Cursor;

        let data = fs::read(path)?;
        let mut cursor = Cursor::new(data);

        let count = cursor.read_u32::<LittleEndian>()?;
        for _ in 0..count {
            let alias_len = cursor.read_u16::<LittleEndian>()? as usize;
            let mut alias_buf = vec![0u8; alias_len];
            cursor.read_exact(&mut alias_buf)?;
            let alias = String::from_utf8(alias_buf)?;

            let module_len = cursor.read_u16::<LittleEndian>()? as usize;
            let mut module_buf = vec![0u8; module_len];
            cursor.read_exact(&mut module_buf)?;
            let module = String::from_utf8(module_buf)?;

            self.modules_alias.entry(alias).or_default().push(module);
        }
        Ok(())
    }

    fn load_modules_symbols(&mut self, module_dir: &Path) -> Result<()> {
        let symbols_file = module_dir.join("modules.symbols");
        if !symbols_file.exists() {
            let symbols_bin = module_dir.join("modules.symbols.bin");
            if symbols_bin.exists() {
                return self.load_modules_symbols_bin(&symbols_bin);
            }
            return Ok(());
        }

        let content = fs::read_to_string(&symbols_file)?;
        for line in content.lines() {
            if let Some((symbol, module)) = line.split_once(' ') {
                let symbol = symbol.trim().to_string();
                let module = Self::normalize_module_name(module.trim());
                self.modules_symbols.entry(symbol).or_default().push(module);
            }
        }
        Ok(())
    }

    fn load_modules_symbols_bin(&mut self, path: &Path) -> Result<()> {
        use byteorder::{LittleEndian, ReadBytesExt};
        use std::io::Cursor;

        let data = fs::read(path)?;
        let mut cursor = Cursor::new(data);

        let count = cursor.read_u32::<LittleEndian>()?;
        for _ in 0..count {
            let symbol_len = cursor.read_u16::<LittleEndian>()? as usize;
            let mut symbol_buf = vec![0u8; symbol_len];
            cursor.read_exact(&mut symbol_buf)?;
            let symbol = String::from_utf8(symbol_buf)?;

            let module_len = cursor.read_u16::<LittleEndian>()? as usize;
            let mut module_buf = vec![0u8; module_len];
            cursor.read_exact(&mut module_buf)?;
            let module = String::from_utf8(module_buf)?;

            self.modules_symbols.entry(symbol).or_default().push(module);
        }
        Ok(())
    }

    fn load_modules_builtin(&mut self, module_dir: &Path) -> Result<()> {
        let builtin_file = module_dir.join("modules.builtin");
        if !builtin_file.exists() {
            let builtin_bin = module_dir.join("modules.builtin.bin");
            if builtin_bin.exists() {
                return self.load_modules_builtin_bin(&builtin_bin);
            }
            return Ok(());
        }

        let content = fs::read_to_string(&builtin_file)?;
        for line in content.lines() {
            let module = Self::normalize_module_name(line.trim());
            if !module.is_empty() {
                self.modules_builtin.insert(module);
            }
        }
        Ok(())
    }

    fn load_modules_builtin_bin(&mut self, path: &Path) -> Result<()> {
        use byteorder::{LittleEndian, ReadBytesExt};
        use std::io::Cursor;

        let data = fs::read(path)?;
        let mut cursor = Cursor::new(data);

        let count = cursor.read_u32::<LittleEndian>()?;
        for _ in 0..count {
            let module_len = cursor.read_u16::<LittleEndian>()? as usize;
            let mut module_buf = vec![0u8; module_len];
            cursor.read_exact(&mut module_buf)?;
            let module = Self::normalize_module_name(&String::from_utf8(module_buf)?);
            self.modules_builtin.insert(module);
        }
        Ok(())
    }

    fn discover_modules(&mut self, module_dir: &Path) -> Result<()> {
        // Known module extensions (including compressed)
        let module_extensions = ["ko", "ko.zst", "ko.xz", "ko.gz", "ko.lz4", "ko.zstd"];
        
        for entry in WalkDir::new(module_dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let path = entry.path();
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            let full_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            
            // Check if it's a module file (including compressed)
            let is_module = module_extensions.iter().any(|me| full_name.ends_with(me)) 
                || ext == "ko";
            
            if is_module {
                match Module::from_file(path, self.kernel_version.clone()) {
                    Ok(module) => {
                        self.by_path.insert(module.path.clone(), module.name.clone());
                        self.modules.insert(module.name.clone(), module);
                    }
                    Err(e) => {
                        tracing::warn!("Failed to parse module {}: {}", path.display(), e);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn resolve_dependencies(&self, modules: &[String]) -> Result<Vec<String>> {
        let mut resolved = HashSet::new();
        let mut stack: Vec<String> = modules.iter().cloned().collect();

        while let Some(module) = stack.pop() {
            if resolved.insert(module.clone()) {
                if let Some(deps) = self.modules_dep.get(&module) {
                    for dep in deps {
                        stack.push(dep.clone());
                    }
                }
                // Also check soft dependencies
                if let Some(softdeps) = self.modules_softdep.get(&module) {
                    for dep in softdeps {
                        if dep.starts_with("pre:") || dep.starts_with("post:") {
                            let dep_name = &dep[4..];
                            stack.push(dep_name.to_string());
                        }
                    }
                }
            }
        }

        Ok(resolved.into_iter().collect())
    }

    pub fn resolve_symbols(&self, symbols: &[String]) -> Result<Vec<String>> {
        let mut modules = HashSet::new();
        for symbol in symbols {
            if let Some(mods) = self.modules_symbols.get(symbol) {
                for m in mods {
                    modules.insert(m.clone());
                }
            }
        }
        Ok(modules.into_iter().collect())
    }

    pub fn resolve_aliases(&self, aliases: &[String]) -> Result<Vec<String>> {
        let mut modules = HashSet::new();
        for alias in aliases {
            if let Some(mods) = self.modules_alias.get(alias) {
                for m in mods {
                    modules.insert(m.clone());
                }
            }
        }
        Ok(modules.into_iter().collect())
    }

    pub fn get_module(&self, name: &str) -> Option<&Module> {
        self.modules.get(name)
    }

    pub fn get_module_path(&self, name: &str) -> Option<&PathBuf> {
        self.by_path.keys().find(|p| p.ends_with(name)).or_else(|| {
            self.modules.get(name).map(|m| &m.path)
        })
    }
}

#[derive(Debug, Clone)]
pub struct ModuleDependency {
    pub module: String,
    pub depends: Vec<String>,
    pub soft_depends: Vec<String>,
    pub required_by: Vec<String>,
}