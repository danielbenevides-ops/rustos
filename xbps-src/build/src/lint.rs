use anyhow::Result;
use regex::Regex;
use std::collections::HashSet;

use crate::template::Template;

/// Lint configuration
#[derive(Debug, Clone)]
pub struct LintConfig {
    pub fix: bool,
}

/// Lint issue severity
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
    Style,
}

/// Lint issue
#[derive(Debug, Clone)]
pub struct LintIssue {
    pub severity: Severity,
    pub code: String,
    pub message: String,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub fix: Option<String>,
}

impl std::fmt::Display for LintIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let severity_str = match self.severity {
            Severity::Error => "ERROR",
            Severity::Warning => "WARNING",
            Severity::Info => "INFO",
            Severity::Style => "STYLE",
        };
        let loc = if let Some(line) = self.line {
            format!(":{}:{}", line, self.column.unwrap_or(0))
        } else {
            String::new()
        };
        write!(
            f,
            "[{}] {}{}: {}",
            severity_str, self.code, loc, self.message
        )?;
        if let Some(ref fix) = self.fix {
            write!(f, " (fix: {})", fix)?;
        }
        Ok(())
    }
}

/// Template linter
pub struct Linter {
    config: LintConfig,
}

impl Linter {
    pub fn new(config: LintConfig) -> Self {
        Self { config }
    }

    /// Lint a template
    pub fn lint(&self, template: &Template) -> Result<Vec<LintIssue>> {
        let mut issues = Vec::new();

        // Run all lint checks
        issues.extend(self.lint_required_fields(template));
        issues.extend(self.lint_version_format(template));
        issues.extend(self.lint_license(template));
        issues.extend(self.lint_dependencies(template));
        issues.extend(self.lint_sources(template));
        issues.extend(self.lint_checksums(template));
        issues.extend(self.lint_build_style(template));
        issues.extend(self.lint_scripts(template));
        issues.extend(self.lint_options(template));
        issues.extend(self.lint_naming(template));
        issues.extend(self.lint_security(template));
        issues.extend(self.lint_best_practices(template));

        Ok(issues)
    }

    /// Check required fields
    fn lint_required_fields(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        if template.pkgname.is_empty() {
            issues.push(LintIssue {
                severity: Severity::Error,
                code: "MISSING_PKGNAME".to_string(),
                message: "Package name (pkgname) is required".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        if template.version.is_empty() {
            issues.push(LintIssue {
                severity: Severity::Error,
                code: "MISSING_VERSION".to_string(),
                message: "Package version is required".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        if template.short_desc.is_empty() {
            issues.push(LintIssue {
                severity: Severity::Error,
                code: "MISSING_SHORT_DESC".to_string(),
                message: "Short description is required".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        if template.license.is_empty() {
            issues.push(LintIssue {
                severity: Severity::Warning,
                code: "MISSING_LICENSE".to_string(),
                message: "License field should be specified".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        if template.homepage.is_none() {
            issues.push(LintIssue {
                severity: Severity::Info,
                code: "MISSING_HOMEPAGE".to_string(),
                message: "Homepage URL is recommended".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        issues
    }

    /// Check version format
    fn lint_version_format(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        // Version should not contain revision
        if template.version.contains('_') {
            issues.push(LintIssue {
                severity: Severity::Error,
                code: "VERSION_CONTAINS_REVISION".to_string(),
                message: "Version should not contain revision (underscore)".to_string(),
                line: None,
                column: None,
                fix: Some("Move revision to separate 'revision' field".to_string()),
            });
        }

        // Check version format (semver-like)
        let version_re = Regex::new(r"^\d+(\.\d+)*([-.](alpha|beta|rc|pre|dev)\d*)?$").unwrap();
        if !version_re.is_match(&template.version) {
            issues.push(LintIssue {
                severity: Severity::Warning,
                code: "UNUSUAL_VERSION_FORMAT".to_string(),
                message: format!("Version '{}' has unusual format", template.version),
                line: None,
                column: None,
                fix: None,
            });
        }

        // Revision should be numeric
        let revision_re = Regex::new(r"^\d+$").unwrap();
        if !revision_re.is_match(&template.revision) {
            issues.push(LintIssue {
                severity: Severity::Warning,
                code: "NON_NUMERIC_REVISION".to_string(),
                message: format!("Revision '{}' should be numeric", template.revision),
                line: None,
                column: None,
                fix: None,
            });
        }

        issues
    }

    /// Check license
    fn lint_license(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        // Known SPDX licenses
        let known_licenses = [
            "MIT",
            "BSD-2-Clause",
            "BSD-3-Clause",
            "BSD-4-Clause",
            "GPL-1.0-only",
            "GPL-2.0-only",
            "GPL-3.0-only",
            "GPL-2.0-or-later",
            "GPL-3.0-or-later",
            "LGPL-2.0-only",
            "LGPL-2.1-only",
            "LGPL-3.0-only",
            "LGPL-2.0-or-later",
            "LGPL-2.1-or-later",
            "LGPL-3.0-or-later",
            "Apache-2.0",
            "MPL-2.0",
            "CDDL-1.0",
            "EPL-2.0",
            "ISC",
            "Zlib",
            "Unlicense",
            "Public Domain",
        ];

        for license in &template.license {
            if !known_licenses.contains(&license.as_str()) {
                issues.push(LintIssue {
                    severity: Severity::Info,
                    code: "UNKNOWN_LICENSE".to_string(),
                    message: format!("License '{}' is not a standard SPDX identifier", license),
                    line: None,
                    column: None,
                    fix: None,
                });
            }
        }

        // Check for custom license without file
        if template.license.iter().any(|l| l.contains("custom")) {
            issues.push(LintIssue {
                severity: Severity::Info,
                code: "CUSTOM_LICENSE".to_string(),
                message: "Custom license used - ensure license file is installed".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        issues
    }

    /// Check dependencies
    fn lint_dependencies(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        // Check for duplicate dependencies
        for dep in &template.depends {
            if template.makedepends.contains(dep) {
                issues.push(LintIssue {
                    severity: Severity::Warning,
                    code: "DUPLICATE_DEPENDENCY".to_string(),
                    message: format!(
                        "Dependency '{}' listed in both depends and makedepends",
                        dep
                    ),
                    line: None,
                    column: None,
                    fix: Some("Remove from makedepends if only needed at runtime".to_string()),
                });
            }
        }

        // Check for versioned dependencies (not recommended in xbps)
        let versioned_re = Regex::new(r"^.+[<>=]=.+$").unwrap();
        for dep in &template.depends {
            if versioned_re.is_match(dep) {
                issues.push(LintIssue {
                    severity: Severity::Warning,
                    code: "VERSIONED_DEPENDENCY".to_string(),
                    message: format!("Versioned dependency '{}' not recommended in xbps", dep),
                    line: None,
                    column: None,
                    fix: Some(
                        "Use virtual packages or minimum version via package revision".to_string(),
                    ),
                });
            }
        }

        // Check for self-dependency
        if template.depends.contains(&template.pkgname) {
            issues.push(LintIssue {
                severity: Severity::Error,
                code: "SELF_DEPENDENCY".to_string(),
                message: format!("Package depends on itself: {}", template.pkgname),
                line: None,
                column: None,
                fix: None,
            });
        }

        // Check hostmakedepends vs makedepends
        for dep in &template.hostmakedepends {
            if template.makedepends.contains(dep) {
                issues.push(LintIssue {
                    severity: Severity::Style,
                    code: "HOSTMAKE_IN_MAKEDEPENDS".to_string(),
                    message: format!("'{}' in both hostmakedepends and makedepends", dep),
                    line: None,
                    column: None,
                    fix: Some("Use hostmakedepends for build-time only tools".to_string()),
                });
            }
        }

        issues
    }

    /// Check sources
    fn lint_sources(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        if template.sources.is_empty() {
            issues.push(LintIssue {
                severity: Severity::Warning,
                code: "NO_SOURCES".to_string(),
                message: "No source URLs specified".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        for source in &template.sources {
            // Check URL format
            if !source.url.starts_with("http://")
                && !source.url.starts_with("https://")
                && !source.url.starts_with("ftp://")
                && !source.url.starts_with("git://")
                && !source.url.starts_with("git+")
            {
                issues.push(LintIssue {
                    severity: Severity::Warning,
                    code: "UNUSUAL_SOURCE_URL".to_string(),
                    message: format!("Unusual source URL scheme: {}", source.url),
                    line: None,
                    column: None,
                    fix: None,
                });
            }

            // Check for version in URL
            let version_in_url = source.url.contains(&template.version);
            if !version_in_url && !template.version.is_empty() {
                issues.push(LintIssue {
                    severity: Severity::Info,
                    code: "VERSION_NOT_IN_URL".to_string(),
                    message: format!("Version '{}' not found in source URL", template.version),
                    line: None,
                    column: None,
                    fix: Some("Consider using ${version} variable in URL".to_string()),
                });
            }

            // Prefer https over http
            if source.url.starts_with("http://") && !source.url.contains("localhost") {
                issues.push(LintIssue {
                    severity: Severity::Style,
                    code: "HTTP_INSTEAD_OF_HTTPS".to_string(),
                    message: format!("Source URL uses HTTP instead of HTTPS: {}", source.url),
                    line: None,
                    column: None,
                    fix: Some("Change to HTTPS if available".to_string()),
                });
            }
        }

        issues
    }

    /// Check checksums
    fn lint_checksums(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        if template.checksums.is_empty() && !template.sources.is_empty() {
            issues.push(LintIssue {
                severity: Severity::Error,
                code: "MISSING_CHECKSUMS".to_string(),
                message: "Checksums are required for all sources".to_string(),
                line: None,
                column: None,
                fix: Some("Run 'xbps-src checksum <pkg>' to generate".to_string()),
            });
        }

        if template.checksums.len() != template.sources.len() {
            issues.push(LintIssue {
                severity: Severity::Error,
                code: "CHECKSUM_COUNT_MISMATCH".to_string(),
                message: format!(
                    "Number of checksums ({}) doesn't match number of sources ({})",
                    template.checksums.len(),
                    template.sources.len()
                ),
                line: None,
                column: None,
                fix: None,
            });
        }

        // Validate SHA256 format
        let sha256_re = Regex::new(r"^[a-fA-F0-9]{64}$").unwrap();
        for (i, checksum) in template.checksums.iter().enumerate() {
            if !sha256_re.is_match(checksum) {
                issues.push(LintIssue {
                    severity: Severity::Error,
                    code: "INVALID_CHECKSUM".to_string(),
                    message: format!("Checksum {} is not a valid SHA256: {}", i + 1, checksum),
                    line: None,
                    column: None,
                    fix: None,
                });
            }
        }

        issues
    }

    /// Check build style
    fn lint_build_style(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        let valid_styles = [
            "gnu",
            "gnu-configure",
            "meson",
            "cmake",
            "cargo",
            "go",
            "python",
            "python3",
            "perl",
            "make",
            "custom",
        ];

        if let Some(ref style) = template.build_style {
            if !valid_styles.contains(&style.as_str()) {
                issues.push(LintIssue {
                    severity: Severity::Warning,
                    code: "UNKNOWN_BUILD_STYLE".to_string(),
                    message: format!("Unknown build style: {}", style),
                    line: None,
                    column: None,
                    fix: None,
                });
            }

            // Check for required dependencies per build style
            match style.as_str() {
                "meson" => {
                    if !template.hostmakedepends.contains(&"meson".to_string()) {
                        issues.push(LintIssue {
                            severity: Severity::Warning,
                            code: "MISSING_MESON_DEP".to_string(),
                            message: "Meson build style requires 'meson' in hostmakedepends"
                                .to_string(),
                            line: None,
                            column: None,
                            fix: Some("Add meson to hostmakedepends".to_string()),
                        });
                    }
                    if !template.hostmakedepends.contains(&"ninja".to_string()) {
                        issues.push(LintIssue {
                            severity: Severity::Warning,
                            code: "MISSING_NINJA_DEP".to_string(),
                            message: "Meson build style requires 'ninja' in hostmakedepends"
                                .to_string(),
                            line: None,
                            column: None,
                            fix: Some("Add ninja to hostmakedepends".to_string()),
                        });
                    }
                }
                "cmake" => {
                    if !template.hostmakedepends.contains(&"cmake".to_string()) {
                        issues.push(LintIssue {
                            severity: Severity::Warning,
                            code: "MISSING_CMAKE_DEP".to_string(),
                            message: "CMake build style requires 'cmake' in hostmakedepends"
                                .to_string(),
                            line: None,
                            column: None,
                            fix: Some("Add cmake to hostmakedepends".to_string()),
                        });
                    }
                }
                "cargo" => {
                    if !template.hostmakedepends.contains(&"rust".to_string())
                        && !template.makedepends.contains(&"rust".to_string())
                    {
                        issues.push(LintIssue {
                            severity: Severity::Warning,
                            code: "MISSING_RUST_DEP".to_string(),
                            message: "Cargo build style requires 'rust' in hostmakedepends or makedepends".to_string(),
                            line: None,
                            column: None,
                            fix: Some("Add rust to hostmakedepends".to_string()),
                        });
                    }
                }
                "go" => {
                    if !template.hostmakedepends.contains(&"go".to_string()) {
                        issues.push(LintIssue {
                            severity: Severity::Warning,
                            code: "MISSING_GO_DEP".to_string(),
                            message: "Go build style requires 'go' in hostmakedepends".to_string(),
                            line: None,
                            column: None,
                            fix: Some("Add go to hostmakedepends".to_string()),
                        });
                    }
                }
                _ => {}
            }
        }

        issues
    }

    /// Check build scripts
    fn lint_scripts(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        // Check for common shell issues in scripts
        for (name, script) in [
            ("build", template.build_script.as_deref()),
            ("pre_build", template.pre_build.as_deref()),
            ("post_build", template.post_build.as_deref()),
            ("pre_install", template.pre_install.as_deref()),
            ("post_install", template.post_install.as_deref()),
            ("pre_remove", template.pre_remove.as_deref()),
            ("post_remove", template.post_remove.as_deref()),
        ] {
            if let Some(script) = script {
                issues.extend(self.lint_shell_script(name, script));
            }
        }

        issues
    }

    /// Lint shell script for common issues (checkbashisms-like)
    fn lint_shell_script(&self, name: &str, script: &str) -> Vec<LintIssue> {
        let mut issues = Vec::new();
        let lines: Vec<&str> = script.lines().collect();

        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            let line_num = i + 1;

            // Skip comments
            if trimmed.starts_with('#') {
                continue;
            }

            // Check for bashisms
            if trimmed.contains("[[") || trimmed.contains("]]") {
                issues.push(LintIssue {
                    severity: Severity::Style,
                    code: "BASHISM_DOUBLE_BRACKETS".to_string(),
                    message: format!(
                        "{}:{} - Use single brackets [ ] for POSIX compliance",
                        name, line_num
                    ),
                    line: Some(line_num),
                    column: None,
                    fix: Some("Replace [[ ]] with [ ]".to_string()),
                });
            }

            if trimmed.contains("==") && !trimmed.contains("==") {
                // This is a heuristic - == in [[ ]] is bashism
                if trimmed.contains("[[") {
                    issues.push(LintIssue {
                        severity: Severity::Style,
                        code: "BASHISM_DOUBLE_EQUALS".to_string(),
                        message: format!(
                            "{}:{} - Use single = for string comparison in [ ]",
                            name, line_num
                        ),
                        line: Some(line_num),
                        column: None,
                        fix: Some("Replace == with =".to_string()),
                    });
                }
            }

            if trimmed.contains("=~") {
                issues.push(LintIssue {
                    severity: Severity::Style,
                    code: "BASHISM_REGEX_MATCH".to_string(),
                    message: format!("{}:{} - Regex match =~ is bash-specific", name, line_num),
                    line: Some(line_num),
                    column: None,
                    fix: Some("Use case statement or grep".to_string()),
                });
            }

            if trimmed.contains("(( ") || trimmed.contains("((") {
                issues.push(LintIssue {
                    severity: Severity::Style,
                    code: "BASHISM_ARITHMETIC".to_string(),
                    message: format!("{}:{} - (( )) arithmetic is bash-specific", name, line_num),
                    line: Some(line_num),
                    column: None,
                    fix: Some("Use $(( )) or expr".to_string()),
                });
            }

            if trimmed.contains("${")
                && (trimmed.contains("##")
                    || trimmed.contains("%%")
                    || trimmed.contains("#")
                    || trimmed.contains("%"))
            {
                // Parameter expansion is OK in POSIX but some forms are bash-specific
            }

            if trimmed.starts_with("function ") {
                issues.push(LintIssue {
                    severity: Severity::Style,
                    code: "BASHISM_FUNCTION_KEYWORD".to_string(),
                    message: format!(
                        "{}:{} - 'function' keyword is bash-specific",
                        name, line_num
                    ),
                    line: Some(line_num),
                    column: None,
                    fix: Some("Use 'func_name() {' instead".to_string()),
                });
            }

            if trimmed.contains("local ") && !trimmed.starts_with("local ") {
                issues.push(LintIssue {
                    severity: Severity::Style,
                    code: "BASHISM_LOCAL".to_string(),
                    message: format!("{}:{} - 'local' is bash-specific", name, line_num),
                    line: Some(line_num),
                    column: None,
                    fix: Some("Use subshell or global variables".to_string()),
                });
            }

            if trimmed.contains("source ") || trimmed.contains(". ") {
                // source is bash, . is POSIX
                if trimmed.contains("source ") {
                    issues.push(LintIssue {
                        severity: Severity::Style,
                        code: "BASHISM_SOURCE".to_string(),
                        message: format!(
                            "{}:{} - 'source' is bash-specific, use '.'",
                            name, line_num
                        ),
                        line: Some(line_num),
                        column: None,
                        fix: Some("Replace 'source' with '.'".to_string()),
                    });
                }
            }

            // Check for unset variables
            let var_re = Regex::new(r"\$(\w+)").unwrap();
            for cap in var_re.captures_iter(trimmed) {
                let var = &cap[1];
                if var
                    .chars()
                    .next()
                    .map(|c| c.is_uppercase())
                    .unwrap_or(false)
                {
                    // Check if it's a known environment variable
                    let known_vars = [
                        "PATH",
                        "HOME",
                        "USER",
                        "SHELL",
                        "TERM",
                        "PWD",
                        "OLDPWD",
                        "CC",
                        "CXX",
                        "AR",
                        "RANLIB",
                        "STRIP",
                        "PKG_CONFIG",
                        "CFLAGS",
                        "CXXFLAGS",
                        "LDFLAGS",
                        "CPPFLAGS",
                        "MAKEFLAGS",
                        "JOBS",
                        "DESTDIR",
                        "PREFIX",
                    ];
                    if !known_vars.contains(&var) && !trimmed.contains(&format!("${}=", var)) {
                        issues.push(LintIssue {
                            severity: Severity::Info,
                            code: "POTENTIALLY_UNSET_VAR".to_string(),
                            message: format!(
                                "{}:{} - Variable ${} may be unset",
                                name, line_num, var
                            ),
                            line: Some(line_num),
                            column: None,
                            fix: Some("Use ${var:-default} or check if set".to_string()),
                        });
                    }
                }
            }

            // Check for cd without error handling
            if trimmed.starts_with("cd ") && !trimmed.contains("||") && !trimmed.contains("&&") {
                issues.push(LintIssue {
                    severity: Severity::Style,
                    code: "CD_WITHOUT_ERROR_CHECK".to_string(),
                    message: format!("{}:{} - 'cd' should have error handling", name, line_num),
                    line: Some(line_num),
                    column: None,
                    fix: Some("Use 'cd dir || exit 1' or 'cd dir && ...'".to_string()),
                });
            }

            // Check for rm -rf without caution
            if trimmed.contains("rm -rf")
                && !trimmed.contains("DESTDIR")
                && !trimmed.contains("destdir")
            {
                issues.push(LintIssue {
                    severity: Severity::Warning,
                    code: "DANGEROUS_RM_RF".to_string(),
                    message: format!(
                        "{}:{} - 'rm -rf' without DESTDIR is dangerous",
                        name, line_num
                    ),
                    line: Some(line_num),
                    column: None,
                    fix: Some("Use 'rm -rf ${DESTDIR}/path' or verify path".to_string()),
                });
            }
        }

        issues
    }

    /// Check options
    fn lint_options(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        let valid_options = [
            "debug",
            "strip",
            "static",
            "shared",
            "docs",
            "man",
            "html",
            "tests",
            "check",
            "bootstrap",
            "noarch",
            "keepempty",
            "nolibtool",
            "noautoconf",
            "noautomake",
            "noreconf",
            "nopkgconfig",
        ];

        for option in &template.options {
            if !valid_options.contains(&option.as_str()) {
                issues.push(LintIssue {
                    severity: Severity::Info,
                    code: "UNKNOWN_OPTION".to_string(),
                    message: format!("Unknown build option: {}", option),
                    line: None,
                    column: None,
                    fix: None,
                });
            }
        }

        // Check for conflicting options
        if template.options.contains(&"static".to_string())
            && template.options.contains(&"shared".to_string())
        {
            issues.push(LintIssue {
                severity: Severity::Warning,
                code: "CONFLICTING_OPTIONS".to_string(),
                message: "Both 'static' and 'shared' options specified".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        issues
    }

    /// Check naming conventions
    fn lint_naming(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        // Package name should be lowercase with hyphens
        let pkgname_re = Regex::new(r"^[a-z0-9][a-z0-9._+-]*$").unwrap();
        if !pkgname_re.is_match(&template.pkgname) {
            issues.push(LintIssue {
                severity: Severity::Warning,
                code: "INVALID_PKGNAME".to_string(),
                message: format!(
                    "Package name '{}' should be lowercase with hyphens/underscores",
                    template.pkgname
                ),
                line: None,
                column: None,
                fix: None,
            });
        }

        // Check for version in package name
        let version_in_name = Regex::new(r"\d+\.\d+").unwrap();
        if version_in_name.is_match(&template.pkgname) {
            issues.push(LintIssue {
                severity: Severity::Warning,
                code: "VERSION_IN_PKGNAME".to_string(),
                message: "Package name appears to contain version number".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        issues
    }

    /// Check security issues
    fn lint_security(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        // Check for insecure URLs
        for source in &template.sources {
            if source.url.starts_with("http://") && !source.url.contains("localhost") {
                issues.push(LintIssue {
                    severity: Severity::Warning,
                    code: "INSECURE_SOURCE_URL".to_string(),
                    message: format!("Source URL uses insecure HTTP: {}", source.url),
                    line: None,
                    column: None,
                    fix: Some("Use HTTPS if available".to_string()),
                });
            }

            // Check for git:// protocol
            if source.url.starts_with("git://") {
                issues.push(LintIssue {
                    severity: Severity::Warning,
                    code: "INSECURE_GIT_PROTOCOL".to_string(),
                    message: format!("Git protocol is unencrypted: {}", source.url),
                    line: None,
                    column: None,
                    fix: Some("Use https:// or git+https://".to_string()),
                });
            }
        }

        // Check for setuid/setgid in build scripts
        for (name, script) in [
            ("build", template.build_script.as_deref()),
            ("pre_install", template.pre_install.as_deref()),
            ("post_install", template.post_install.as_deref()),
        ] {
            if let Some(script) = script {
                if script.contains("chmod +s")
                    || script.contains("chmod 4755")
                    || script.contains("chmod 2755")
                {
                    issues.push(LintIssue {
                        severity: Severity::Warning,
                        code: "SETUID_IN_SCRIPT".to_string(),
                        message: format!("{}: Script sets setuid/setgid bits", name),
                        line: None,
                        column: None,
                        fix: Some("Avoid setuid binaries; use capabilities or polkit".to_string()),
                    });
                }
            }
        }

        issues
    }

    /// Check best practices
    fn lint_best_practices(&self, template: &Template) -> Vec<LintIssue> {
        let mut issues = Vec::new();

        // Check for maintainer
        if template.maintainer.is_none() {
            issues.push(LintIssue {
                severity: Severity::Info,
                code: "MISSING_MAINTAINER".to_string(),
                message: "Maintainer field is recommended".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        // Check for long description
        if template.long_desc.is_none() {
            issues.push(LintIssue {
                severity: Severity::Info,
                code: "MISSING_LONG_DESC".to_string(),
                message: "Long description is recommended for better package metadata".to_string(),
                line: None,
                column: None,
                fix: None,
            });
        }

        // Check for empty build script when using custom style
        if template.build_style.as_deref() == Some("custom") && template.build_script.is_none() {
            issues.push(LintIssue {
                severity: Severity::Warning,
                code: "EMPTY_CUSTOM_BUILD".to_string(),
                message: "Custom build style requires a build() function".to_string(),
                line: None,
                column: None,
                fix: Some("Add build() function to template".to_string()),
            });
        }

        // Check for unused variables
        let used_vars: HashSet<String> = [
            "pkgname",
            "version",
            "revision",
            "build_style",
            "short_desc",
            "homepage",
            "license",
            "maintainer",
            "depends",
            "makedepends",
            "hostmakedepends",
            "checkdepends",
            "sources",
            "checksums",
            "options",
            "build_prefix",
            "configure_script",
            "make_cmd",
            "make_install_cmd",
            "noarch",
            "archs",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();

        for var in template.env.keys() {
            if !used_vars.contains(var) && !var.starts_with("func_") {
                issues.push(LintIssue {
                    severity: Severity::Info,
                    code: "UNUSED_VARIABLE".to_string(),
                    message: format!("Environment variable '{}' may be unused", var),
                    line: None,
                    column: None,
                    fix: None,
                });
            }
        }

        issues
    }
}

/// Auto-fix linting issues where possible
pub struct LintFixer {
    config: LintConfig,
}

impl LintFixer {
    pub fn new(config: LintConfig) -> Self {
        Self { config }
    }

    /// Fix linting issues in template file
    pub fn fix(&self, template: &Template, issues: &[LintIssue]) -> Result<String> {
        let content = std::fs::read_to_string(&template.file_path)?;
        let mut lines: Vec<String> = content.lines().map(|s| s.to_string()).collect();

        // Sort issues by line number (descending) so fixes don't shift line numbers
        let mut sorted_issues = issues.to_vec();
        sorted_issues.sort_by(|a, b| {
            b.line
                .unwrap_or(usize::MAX)
                .cmp(&a.line.unwrap_or(usize::MAX))
        });

        for issue in sorted_issues {
            if let Some(ref fix) = issue.fix {
                self.apply_fix(&mut lines, &issue, fix)?;
            }
        }

        Ok(lines.join("\n"))
    }

    fn apply_fix(&self, lines: &mut [String], issue: &LintIssue, _fix: &str) -> Result<()> {
        match issue.code.as_str() {
            "BASHISM_DOUBLE_BRACKETS" => {
                if let Some(line_num) = issue.line {
                    let idx = line_num - 1;
                    if idx < lines.len() {
                        lines[idx] = lines[idx].replace("[[", "[").replace("]]", "]");
                    }
                }
            }
            "BASHISM_DOUBLE_EQUALS" => {
                if let Some(line_num) = issue.line {
                    let idx = line_num - 1;
                    if idx < lines.len() {
                        // Only replace == inside [[ ]]
                        if lines[idx].contains("[[") {
                            lines[idx] = lines[idx].replace("==", "=");
                        }
                    }
                }
            }
            "BASHISM_FUNCTION_KEYWORD" => {
                if let Some(line_num) = issue.line {
                    let idx = line_num - 1;
                    if idx < lines.len() {
                        if let Some(pos) = lines[idx].find("function ") {
                            lines[idx] = lines[idx][..pos].to_string() + &lines[idx][pos + 9..];
                        }
                    }
                }
            }
            "BASHISM_SOURCE" => {
                if let Some(line_num) = issue.line {
                    let idx = line_num - 1;
                    if idx < lines.len() {
                        lines[idx] = lines[idx].replace("source ", ". ");
                    }
                }
            }
            "HTTP_INSTEAD_OF_HTTPS" => {
                if let Some(line_num) = issue.line {
                    let idx = line_num - 1;
                    if idx < lines.len() {
                        lines[idx] = lines[idx].replace("http://", "https://");
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}
