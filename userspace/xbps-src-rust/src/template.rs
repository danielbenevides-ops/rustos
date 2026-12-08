use anyhow::{Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Represents a parsed xbps-src template
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Template {
    /// Package name
    pub pkgname: String,
    /// Package version
    pub version: String,
    /// Package revision
    pub revision: String,
    /// Build style (gnu, meson, cmake, cargo, go, python, perl, etc.)
    pub build_style: Option<String>,
    /// Short description
    pub short_desc: String,
    /// Long description
    pub long_desc: Option<String>,
    /// Homepage URL
    pub homepage: Option<String>,
    /// License(s)
    pub license: Vec<String>,
    /// Maintainer
    pub maintainer: Option<String>,
    /// Build dependencies (hostmakedepends)
    pub hostmakedepends: Vec<String>,
    /// Build dependencies (makedepends)
    pub makedepends: Vec<String>,
    /// Runtime dependencies
    pub depends: Vec<String>,
    /// Check dependencies
    pub checkdepends: Vec<String>,
    /// Provides
    pub provides: Vec<String>,
    /// Conflicts
    pub conflicts: Vec<String>,
    /// Replaces
    pub replaces: Vec<String>,
    /// Source URLs and checksums
    pub sources: Vec<Source>,
    /// Distfiles (additional files to download)
    pub distfiles: Vec<String>,
    /// Checksums (sha256)
    pub checksums: Vec<String>,
    /// Build options
    pub options: Vec<String>,
    /// Configure script
    pub configure_script: Option<String>,
    /// Make command
    pub make_cmd: Option<String>,
    /// Make install command
    pub make_install_cmd: Option<String>,
    /// Build script (custom build function)
    pub build_script: Option<String>,
    /// Pre-build script
    pub pre_build: Option<String>,
    /// Post-build script
    pub post_build: Option<String>,
    /// Pre-install script
    pub pre_install: Option<String>,
    /// Post-install script
    pub post_install: Option<String>,
    /// Pre-remove script
    pub pre_remove: Option<String>,
    /// Post-remove script
    pub post_remove: Option<String>,
    /// Architecture restrictions
    pub archs: Vec<String>,
    /// Noarch package
    pub noarch: bool,
    /// Restricted package
    pub restricted: bool,
    /// Build prefix
    pub build_prefix: Option<String>,
    /// Build wrapper
    pub build_wrapper: Vec<String>,
    /// Environment variables
    pub env: HashMap<String, String>,
    /// Template file path
    pub file_path: PathBuf,
    /// Category
    pub category: String,
}

/// Source entry with URL and checksum
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub url: String,
    pub checksum: Option<String>,
    pub filename: Option<String>,
}

/// Configuration for template parsing
#[derive(Debug, Clone)]
pub struct TemplateParserConfig {
    pub templates_dir: PathBuf,
}

impl Default for TemplateParserConfig {
    fn default() -> Self {
        Self {
            templates_dir: PathBuf::from("templates"),
        }
    }
}

/// Template parser for xbps-src templates
pub struct TemplateParser {
    config: TemplateParserConfig,
}

impl TemplateParser {
    pub fn new(config: TemplateParserConfig) -> Self {
        Self { config }
    }

    /// Parse a template file
    pub fn parse(&self, path: &Path) -> Result<Template> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read template file: {}", path.display()))?;

        let mut template = Template::default();
        template.file_path = path.to_path_buf();

        // Extract category from path
        if let Some(parent) = path.parent() {
            if let Some(cat) = parent.file_name() {
                template.category = cat.to_string_lossy().to_string();
            }
        }

        self.parse_content(&content, &mut template)?;

        Ok(template)
    }

    /// Parse template content
    fn parse_content(&self, content: &str, template: &mut Template) -> Result<()> {
        let lines: Vec<&str> = content.lines().collect();
        let mut i = 0;

        while i < lines.len() {
            let line = lines[i].trim();

            // Skip comments and empty lines
            if line.is_empty() || line.starts_with('#') {
                i += 1;
                continue;
            }

            // Handle multi-line variable assignments
            if let Some((key, value)) = self.parse_assignment(line) {
                self.set_variable(template, &key, &value)?;
                i += 1;
                continue;
            }

            // Handle function definitions
            if line.starts_with("build()") || line.starts_with("build_style=") {
                // Handle build style specially
                if line.starts_with("build_style=") {
                    if let Some((_, value)) = self.parse_assignment(line) {
                        template.build_style = Some(value);
                    }
                } else {
                    // Parse build function
                    let (script, next_i) = self.parse_function(&lines, i)?;
                    template.build_script = Some(script);
                    i = next_i;
                    continue;
                }
            } else if self.is_function_start(line) {
                let (func_name, script, next_i) = self.parse_named_function(&lines, i)?;
                self.set_function(template, &func_name, script)?;
                i = next_i;
                continue;
            }

            i += 1;
        }

        // Post-process
        self.post_process(template)?;

        Ok(())
    }

    /// Parse a simple assignment line
    fn parse_assignment(&self, line: &str) -> Option<(String, String)> {
        // Handle array assignments: var=(item1 item2 ...)
        let array_re = Regex::new(r"^(\w+)=\((.*)\)$").unwrap();
        if let Some(caps) = array_re.captures(line) {
            let key = caps[1].to_string();
            let value = caps[2].trim().to_string();
            return Some((key, value));
        }

        // Handle simple assignments: var="value" or var=value
        let simple_re = Regex::new(r#"^(\w+)=["']?([^"']*)["']?$"#).unwrap();
        if let Some(caps) = simple_re.captures(line) {
            let key = caps[1].to_string();
            let value = caps[2].to_string();
            return Some((key, value));
        }

        None
    }

    /// Check if line starts a function definition
    fn is_function_start(&self, line: &str) -> bool {
        line.ends_with("() {") || line.ends_with("() { ")
    }

    /// Parse a function body
    fn parse_function(&self, lines: &[&str], start: usize) -> Result<(String, usize)> {
        let mut script = String::new();
        let mut brace_count = 0;
        let mut i = start;

        // Skip the function signature line
        while i < lines.len() {
            let line = lines[i];

            // Count braces
            for ch in line.chars() {
                if ch == '{' {
                    brace_count += 1;
                } else if ch == '}' {
                    brace_count -= 1;
                }
            }

            script.push_str(line);
            script.push('\n');

            if brace_count == 0 {
                break;
            }
            i += 1;
        }

        Ok((script.trim().to_string(), i))
    }

    /// Parse a named function
    fn parse_named_function(&self, lines: &[&str], start: usize) -> Result<(String, String, usize)> {
        let line = lines[start].trim();
        let func_name = line.split("()").next().unwrap_or("").trim().to_string();

        let (script, next_i) = self.parse_function(lines, start)?;
        Ok((func_name, script, next_i))
    }

    /// Set a variable on the template
    fn set_variable(&self, template: &mut Template, key: &str, value: &str) -> Result<()> {
        match key {
            "pkgname" => template.pkgname = value.to_string(),
            "version" => template.version = value.to_string(),
            "revision" => template.revision = value.to_string(),
            "build_style" => template.build_style = Some(value.to_string()),
            "short_desc" => template.short_desc = value.to_string(),
            "long_desc" => template.long_desc = Some(value.to_string()),
            "homepage" => template.homepage = Some(value.to_string()),
            "maintainer" => template.maintainer = Some(value.to_string()),
            "configure_script" => template.configure_script = Some(value.to_string()),
            "make_cmd" => template.make_cmd = Some(value.to_string()),
            "make_install_cmd" => template.make_install_cmd = Some(value.to_string()),
            "build_prefix" => template.build_prefix = Some(value.to_string()),
            "noarch" => template.noarch = value == "yes" || value == "true" || value == "1",
            "restricted" => template.restricted = value == "yes" || value == "true" || value == "1",
            _ if key.ends_with("depends") || key.ends_with("makedepends") || key.ends_with("hostmakedepends") => {
                let items = self.parse_array(value);
                match key {
                    "depends" => template.depends = items,
                    "makedepends" => template.makedepends = items,
                    "hostmakedepends" => template.hostmakedepends = items,
                    "checkdepends" => template.checkdepends = items,
                    _ => {}
                }
            }
            _ if key == "provides" => template.provides = self.parse_array(value),
            _ if key == "conflicts" => template.conflicts = self.parse_array(value),
            _ if key == "replaces" => template.replaces = self.parse_array(value),
            _ if key == "license" => template.license = self.parse_array(value),
            _ if key == "options" => template.options = self.parse_array(value),
            _ if key == "archs" => template.archs = self.parse_array(value),
            _ if key == "build_wrapper" => template.build_wrapper = self.parse_array(value),
            _ if key == "distfiles" => template.distfiles = self.parse_array(value),
            _ if key == "checksums" => template.checksums = self.parse_array(value),
            _ if key == "source" => {
                // Handle source array
                let items = self.parse_array(value);
                for item in items {
                    template.sources.push(Source {
                        url: item,
                        checksum: None,
                        filename: None,
                    });
                }
            }
            _ => {
                // Environment variable
                template.env.insert(key.to_string(), value.to_string());
            }
        }
        Ok(())
    }

    /// Parse array value (space-separated)
    fn parse_array(&self, value: &str) -> Vec<String> {
        value.split_whitespace().map(|s| s.to_string()).collect()
    }

    /// Set a function on the template
    fn set_function(&self, template: &mut Template, name: &str, script: String) -> Result<()> {
        match name {
            "pre_build" => template.pre_build = Some(script),
            "post_build" => template.post_build = Some(script),
            "pre_install" => template.pre_install = Some(script),
            "post_install" => template.post_install = Some(script),
            "pre_remove" => template.pre_remove = Some(script),
            "post_remove" => template.post_remove = Some(script),
            _ => {
                // Store as env or custom
                template.env.insert(format!("func_{}", name), script);
            }
        }
        Ok(())
    }

    /// Post-process template (resolve variables, etc.)
    fn post_process(&self, template: &mut Template) -> Result<()> {
        // Set defaults
        if template.revision.is_empty() {
            template.revision = "1".to_string();
        }

        // Resolve variables in strings
        let vars = self.extract_variables(template);
        self.resolve_variables(template, &vars)?;

        Ok(())
    }

    /// Extract all variables from template
    fn extract_variables(&self, template: &Template) -> HashMap<String, String> {
        let mut vars = HashMap::new();
        vars.insert("pkgname".to_string(), template.pkgname.clone());
        vars.insert("version".to_string(), template.version.clone());
        vars.insert("revision".to_string(), template.revision.clone());
        vars.insert("build_prefix".to_string(), template.build_prefix.clone().unwrap_or_default());

        // Add env vars
        for (k, v) in &template.env {
            vars.insert(k.clone(), v.clone());
        }

        vars
    }

    /// Resolve ${var} and $var in template strings
    fn resolve_variables(&self, template: &mut Template, vars: &HashMap<String, String>) -> Result<()> {
        let re = Regex::new(r"\$\{(\w+)\}|\$(\w+)").unwrap();

        let resolve = |s: &mut String| {
            *s = re.replace_all(s, |caps: &regex::Captures| {
                let var_name = caps.get(1).or_else(|| caps.get(2)).map(|m| m.as_str()).unwrap_or("");
                vars.get(var_name).cloned().unwrap_or_default()
            }).to_string();
        };

        resolve(&mut template.short_desc);
        if let Some(ref mut s) = template.long_desc { resolve(s); }
        if let Some(ref mut s) = template.homepage { resolve(s); }
        if let Some(ref mut s) = template.build_script { resolve(s); }
        if let Some(ref mut s) = template.pre_build { resolve(s); }
        if let Some(ref mut s) = template.post_build { resolve(s); }
        if let Some(ref mut s) = template.pre_install { resolve(s); }
        if let Some(ref mut s) = template.post_install { resolve(s); }
        if let Some(ref mut s) = template.pre_remove { resolve(s); }
        if let Some(ref mut s) = template.post_remove { resolve(s); }
        if let Some(ref mut s) = template.configure_script { resolve(s); }

        for source in &mut template.sources {
            resolve(&mut source.url);
        }

        for dep in &mut template.depends { resolve(dep); }
        for dep in &mut template.makedepends { resolve(dep); }
        for dep in &mut template.hostmakedepends { resolve(dep); }
        for dep in &mut template.checkdepends { resolve(dep); }

        Ok(())
    }

    /// Find all templates in the templates directory
    pub fn find_templates(&self) -> Result<Vec<PathBuf>> {
        let mut templates = Vec::new();
        for entry in WalkDir::new(&self.config.templates_dir) {
            let entry = entry?;
            let path = entry.path();
            if path.file_name() == Some(std::ffi::OsStr::new("template")) {
                templates.push(path.to_path_buf());
            }
        }
        Ok(templates)
    }

    /// Load template by package name
    pub fn load_by_name(&self, name: &str) -> Result<Template> {
        // Search in all categories
        for entry in WalkDir::new(&self.config.templates_dir) {
            let entry = entry?;
            let path = entry.path();
            if path.file_name() == Some(std::ffi::OsStr::new("template")) {
                let template = self.parse(path)?;
                if template.pkgname == name {
                    return Ok(template);
                }
            }
        }
        anyhow::bail!("Template not found for package: {}", name)
    }
}

impl Default for Template {
    fn default() -> Self {
        Self {
            pkgname: String::new(),
            version: String::new(),
            revision: "1".to_string(),
            build_style: None,
            short_desc: String::new(),
            long_desc: None,
            homepage: None,
            license: Vec::new(),
            maintainer: None,
            hostmakedepends: Vec::new(),
            makedepends: Vec::new(),
            depends: Vec::new(),
            checkdepends: Vec::new(),
            provides: Vec::new(),
            conflicts: Vec::new(),
            replaces: Vec::new(),
            sources: Vec::new(),
            distfiles: Vec::new(),
            checksums: Vec::new(),
            options: Vec::new(),
            configure_script: None,
            make_cmd: None,
            make_install_cmd: None,
            build_script: None,
            pre_build: None,
            post_build: None,
            pre_install: None,
            post_install: None,
            pre_remove: None,
            post_remove: None,
            archs: Vec::new(),
            noarch: false,
            restricted: false,
            build_prefix: None,
            build_wrapper: Vec::new(),
            env: HashMap::new(),
            file_path: PathBuf::new(),
            category: String::new(),
        }
    }
}

impl std::fmt::Display for Template {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "Package: {}", self.pkgname)?;
        writeln!(f, "Version: {}-{}", self.version, self.revision)?;
        writeln!(f, "Category: {}", self.category)?;
        writeln!(f, "Description: {}", self.short_desc)?;
        if let Some(ref desc) = self.long_desc {
            writeln!(f, "Long Description: {}", desc)?;
        }
        if let Some(ref hp) = self.homepage {
            writeln!(f, "Homepage: {}", hp)?;
        }
        writeln!(f, "License: {}", self.license.join(", "))?;
        writeln!(f, "Build Style: {}", self.build_style.as_deref().unwrap_or("custom"))?;
        writeln!(f, "Host Build Deps: {}", self.hostmakedepends.join(", "))?;
        writeln!(f, "Build Deps: {}", self.makedepends.join(", "))?;
        writeln!(f, "Run Deps: {}", self.depends.join(", "))?;
        writeln!(f, "Check Deps: {}", self.checkdepends.join(", "))?;
        writeln!(f, "Sources:")?;
        for src in &self.sources {
            writeln!(f, "  {}", src.url)?;
        }
        writeln!(f, "Options: {}", self.options.join(", "))?;
        Ok(())
    }
}