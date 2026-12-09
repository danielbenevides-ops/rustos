//! Output formatting for CLI.

use portable_core::{Package, PackageMetadata, PackageFormat, Architecture};
use portable_installer::InstalledPackageInfo;
use serde::{Serialize, Serializer};
use std::collections::HashMap;

/// Output formatter
pub struct OutputFormatter {
    format: super::OutputFormat,
    use_colors: bool,
}

impl OutputFormatter {
    pub fn new(format: super::OutputFormat, use_colors: bool) -> Self {
        Self { format, use_colors }
    }

    /// Format package metadata
    pub fn format_package(&self, package: &Package) -> String {
        match self.format {
            super::OutputFormat::Json => self.format_package_json(package),
            super::OutputFormat::Table => self.format_package_table(package),
            super::OutputFormat::Plain => self.format_package_plain(package),
            super::OutputFormat::Auto => {
                if atty::is(atty::Stream::Stdout) {
                    self.format_package_table(package)
                } else {
                    self.format_package_json(package)
                }
            }
        }
    }

    /// Format package list
    pub fn format_package_list(&self, packages: &[InstalledPackageInfo]) -> String {
        match self.format {
            super::OutputFormat::Json => self.format_list_json(packages),
            super::OutputFormat::Table => self.format_list_table(packages),
            super::OutputFormat::Plain => self.format_list_plain(packages),
            super::OutputFormat::Auto => {
                if atty::is(atty::Stream::Stdout) {
                    self.format_list_table(packages)
                } else {
                    self.format_list_json(packages)
                }
            }
        }
    }

    /// Format repository list
    pub fn format_repo_list(&self, repos: &[RepoInfo]) -> String {
        match self.format {
            super::OutputFormat::Json => self.format_repos_json(repos),
            super::OutputFormat::Table => self.format_repos_table(repos),
            super::OutputFormat::Plain => self.format_repos_plain(repos),
            super::OutputFormat::Auto => {
                if atty::is(atty::Stream::Stdout) {
                    self.format_repos_table(repos)
                } else {
                    self.format_repos_json(repos)
                }
            }
        }
    }

    fn format_package_json(&self, package: &Package) -> String {
        serde_json::to_string_pretty(&PackageOutput::from(package)).unwrap()
    }

    fn format_package_table(&self, package: &Package) -> String {
        let mut output = String::new();
        let meta = &package.metadata;
        
        output.push_str(&format!("{}: {}\n", "Name".bold(), meta.name.cyan()));
        output.push_str(&format!("{}: {}\n", "Version".bold(), meta.version.to_string().yellow()));
        output.push_str(&format!("{}: {}\n", "Format".bold(), format!("{:?}", meta.format).green()));
        output.push_str(&format!("{}: {}\n", "Architecture".bold(), meta.architecture.to_string().magenta()));
        output.push_str(&format!("{}: {}\n", "Size".bold(), format_bytes(meta.installed_size)));
        output.push_str(&format!("{}: {}\n", "Download Size".bold(), format_bytes(meta.download_size)));
        output.push_str(&format!("{}: {}\n", "Hash".bold(), meta.hash.to_hex().dimmed()));
        
        if !meta.description.is_empty() {
            output.push_str(&format!("{}: {}\n", "Description".bold(), meta.description));
        }
        
        if !meta.depends.is_empty() {
            output.push_str(&format!("{}: {}\n", "Dependencies".bold(), meta.depends.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
        
        output
    }

    fn format_package_plain(&self, package: &Package) -> String {
        let meta = &package.metadata;
        format!("{} {} {} {} {}", 
            meta.name, 
            meta.version, 
            meta.architecture, 
            meta.format, 
            format_bytes(meta.installed_size)
        )
    }

    fn format_list_json(&self, packages: &[InstalledPackageInfo]) -> String {
        serde_json::to_string_pretty(packages).unwrap()
    }

    fn format_list_table(&self, packages: &[InstalledPackageInfo]) -> String {
        use std::collections::HashMap;
        
        let mut grouped: HashMap<String, Vec<&InstalledPackageInfo>> = HashMap::new();
        for pkg in packages {
            grouped.entry(pkg.name.clone()).or_default().push(pkg);
        }

        let mut output = String::new();
        for (name, versions) in grouped {
            let latest = versions.iter().max_by_key(|p| &p.version).unwrap();
            output.push_str(&format!("{} {} {}\n", 
                name.cyan(),
                latest.version.yellow(),
                format!("({})", latest.architecture).dimmed()
            ));
        }
        output
    }

    fn format_list_plain(&self, packages: &[InstalledPackageInfo]) -> String {
        packages.iter()
            .map(|p| format!("{} {} {}", p.name, p.version, p.architecture))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn format_repos_json(&self, repos: &[RepoInfo]) -> String {
        serde_json::to_string_pretty(repos).unwrap()
    }

    fn format_repos_table(&self, repos: &[RepoInfo]) -> String {
        let mut output = String::new();
        for repo in repos {
            output.push_str(&format!("{} {} {} {}\n",
                repo.name.cyan(),
                repo.url.dimmed(),
                repo.channel.yellow(),
                if repo.enabled { "enabled".green() } else { "disabled".red() }
            ));
        }
        output
    }

    fn format_repos_plain(&self, repos: &[RepoInfo]) -> String {
        repos.iter()
            .map(|r| format!("{} {} {}", r.name, r.url, r.channel))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Package output for JSON serialization
#[derive(Serialize)]
struct PackageOutput {
    name: String,
    version: String,
    format: String,
    architecture: String,
    size: u64,
    download_size: u64,
    hash: String,
    description: String,
    dependencies: Vec<String>,
    provides: Vec<String>,
    conflicts: Vec<String>,
}

impl From<&Package> for PackageOutput {
    fn from(package: &Package) -> Self {
        let meta = &package.metadata;
        Self {
            name: meta.name.clone(),
            version: meta.version.to_string(),
            format: format!("{:?}", meta.format),
            architecture: meta.architecture.to_string(),
            size: meta.installed_size,
            download_size: meta.download_size,
            hash: meta.hash.to_hex(),
            description: meta.description.clone(),
            dependencies: meta.depends.keys().cloned().collect(),
            provides: meta.provides.clone(),
            conflicts: meta.conflicts.clone(),
        }
    }
}

/// Repository info
#[derive(Serialize)]
pub struct RepoInfo {
    pub name: String,
    pub url: String,
    pub channel: String,
    pub priority: i32,
    pub enabled: bool,
    pub package_count: usize,
}

/// Format bytes as human-readable string
fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;
    
    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }
    
    if unit_idx == 0 {
        format!("{} {}", size as u64, UNITS[unit_idx])
    } else {
        format!("{:.1} {}", size, UNITS[unit_idx])
    }
}

/// Progress bar formatter
pub struct ProgressBarFormatter {
    width: usize,
    show_percent: bool,
    show_speed: bool,
    show_eta: bool,
}

impl ProgressBarFormatter {
    pub fn new(width: usize) -> Self {
        Self {
            width,
            show_percent: true,
            show_speed: true,
            show_eta: true,
        }
    }

    pub fn format(&self, current: u64, total: u64, label: &str) -> String {
        let percent = if total > 0 {
            (current as f64 / total as f64 * 100.0) as u32
        } else {
            0
        };

        let filled = (self.width * percent / 100) as usize;
        let bar = "█".repeat(filled) + &"░".repeat(self.width - filled);
        
        let mut output = format!("{} [{}]", label, bar);
        
        if self.show_percent {
            output.push_str(&format!(" {}%", percent));
        }
        
        output.push_str(&format!(" {}/{}", format_bytes(current), format_bytes(total)));
        
        output
    }
}

/// Table formatter for structured output
pub struct TableFormatter {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    alignments: Vec<Alignment>,
}

#[derive(Debug, Clone, Copy)]
pub enum Alignment {
    Left,
    Center,
    Right,
}

impl TableFormatter {
    pub fn new(headers: Vec<String>) -> Self {
        let alignments = vec![Alignment::Left; headers.len()];
        Self {
            headers,
            rows: Vec::new(),
            alignments,
        }
    }

    pub fn with_alignments(mut self, alignments: Vec<Alignment>) -> Self {
        self.alignments = alignments;
        self
    }

    pub fn add_row(&mut self, row: Vec<String>) {
        self.rows.push(row);
    }

    pub fn render(&self) -> String {
        if self.headers.is_empty() && self.rows.is_empty() {
            return String::new();
        }

        // Calculate column widths
        let mut widths = self.headers.iter().map(|h| h.len()).collect::<Vec<_>>();
        for row in &self.rows {
            for (i, cell) in row.iter().enumerate() {
                if i < widths.len() {
                    widths[i] = widths[i].max(cell.len());
                }
            }
        }

        let mut output = String::new();
        
        // Header
        output.push_str(&self.render_row(&self.headers, &widths, true));
        output.push_str(&self.render_separator(&widths));
        
        // Rows
        for row in &self.rows {
            output.push_str(&self.render_row(row, &widths, false));
        }
        
        output
    }

    fn render_row(&self, cells: &[String], widths: &[usize], is_header: bool) -> String {
        let mut row = String::new();
        row.push_str("│ ");
        
        for (i, cell) in cells.iter().enumerate() {
            if i >= widths.len() { break; }
            
            let width = widths[i];
            let align = self.alignments.get(i).copied().unwrap_or(Alignment::Left);
            
            let formatted = match align {
                Alignment::Left => format!("{:<width$}", cell),
                Alignment::Center => format!("{:^width$}", cell),
                Alignment::Right => format!("{:>width$}", cell),
            };
            
            row.push_str(&formatted);
            if i < cells.len() - 1 {
                row.push_str(" │ ");
            }
        }
        
        row.push_str(" │\n");
        row
    }

    fn render_separator(&self, widths: &[usize]) -> String {
        let mut sep = String::new();
        sep.push_str("├");
        
        for (i, width) in widths.iter().enumerate() {
            sep.push_str(&"─".repeat(width + 2));
            if i < widths.len() - 1 {
                sep.push_str("┼");
            }
        }
        
        sep.push_str("┤\n");
        sep
    }
}