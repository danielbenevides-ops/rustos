//! WCAG configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::KeybindingConfig;

/// WCAG configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WcagConfig {
    /// Checklist configuration
    pub checklist: ChecklistConfig,
    /// Evaluator configuration
    pub evaluator: EvaluatorConfig,
    /// Reporter configuration
    pub reporter: ReporterConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
}

/// Checklist configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecklistConfig {
    /// Enable WCAG 2.1
    pub wcag21: bool,
    /// Enable WCAG 2.2
    pub wcag22: bool,
    /// Target conformance level
    pub target_level: ConformanceLevel,
    /// Custom criteria
    pub custom_criteria: Vec<CustomCriterion>,
    /// Checklist file
    pub checklist_file: Option<String>,
}

impl Default for ChecklistConfig {
    fn default() -> Self {
        Self {
            wcag21: true,
            wcag22: true,
            target_level: ConformanceLevel::AA,
            custom_criteria: vec![],
            checklist_file: None,
        }
    }
}

/// Conformance level
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "uppercase")]
pub enum ConformanceLevel {
    A,
    AA,
    AAA,
}

/// Custom criterion
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomCriterion {
    /// Criterion ID
    pub id: String,
    /// Name
    pub name: String,
    /// Description
    pub description: String,
    /// Level
    pub level: ConformanceLevel,
    /// Principle
    pub principle: Principle,
    /// Guideline
    pub guideline: String,
}

/// WCAG Principle
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Principle {
    Perceivable,
    Operable,
    Understandable,
    Robust,
}

/// Evaluator configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatorConfig {
    /// Enable auto-evaluation
    pub auto_evaluate: bool,
    /// Evaluation interval (ms)
    pub interval: u32,
    /// Check on focus change
    pub check_on_focus: bool,
    /// Check on content change
    pub check_on_content_change: bool,
    /// Severity threshold
    pub severity_threshold: Severity,
}

impl Default for EvaluatorConfig {
    fn default() -> Self {
        Self {
            auto_evaluate: true,
            interval: 5000,
            check_on_focus: true,
            check_on_content_change: true,
            severity_threshold: Severity::Warning,
        }
    }
}

/// Severity level
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Error,
    Critical,
}

/// Reporter configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReporterConfig {
    /// Enable reporter
    pub enabled: bool,
    /// Report format
    pub format: ReportFormat,
    /// Output directory
    pub output_dir: Option<String>,
    /// Include passed criteria
    pub include_passed: bool,
    /// Include metadata
    pub include_metadata: bool,
}

impl Default for ReporterConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            format: ReportFormat::Json,
            output_dir: None,
            include_passed: false,
            include_metadata: true,
        }
    }
}

/// Report format
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    Json,
    Html,
    Markdown,
    Csv,
}

/// General settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable WCAG on startup
    pub enabled: bool,
    /// Auto-start with desktop session
    pub autostart: bool,
    /// Enable debug logging
    pub debug: bool,
    /// Configuration file path
    pub config_path: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            autostart: true,
            debug: false,
            config_path: None,
        }
    }
}

impl Default for WcagConfig {
    fn default() -> Self {
        Self {
            checklist: ChecklistConfig::default(),
            evaluator: EvaluatorConfig::default(),
            reporter: ReporterConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
        }
    }
}