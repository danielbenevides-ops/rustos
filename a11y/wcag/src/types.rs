//! WCAG types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::types::{Point, Rectangle};

/// WCAG criterion
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WcagCriterion {
    /// Criterion ID (e.g., "1.1.1")
    pub id: String,
    /// Criterion name
    pub name: String,
    /// Description
    pub description: String,
    /// Principle
    pub principle: Principle,
    /// Guideline
    pub guideline: String,
    /// Conformance level
    pub level: ConformanceLevel,
    /// WCAG version
    pub version: WcagVersion,
    /// Techniques
    pub techniques: Vec<Technique>,
    /// Test procedures
    pub tests: Vec<TestProcedure>,
    /// Metadata
    pub metadata: CriterionMetadata,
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

/// Conformance level
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "uppercase")]
pub enum ConformanceLevel {
    A,
    AA,
    AAA,
}

/// WCAG version
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WcagVersion {
    V2_1,
    V2_2,
}

/// Technique
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Technique {
    /// Technique ID
    pub id: String,
    /// Name
    pub name: String,
    /// Description
    pub description: String,
    /// Type
    pub technique_type: TechniqueType,
    /// Applicable criteria
    pub criteria: Vec<String>,
}

/// Technique type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TechniqueType {
    Sufficient,
    Advisory,
    Failure,
}

/// Test procedure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestProcedure {
    /// Procedure ID
    pub id: String,
    /// Name
    pub name: String,
    /// Description
    pub description: String,
    /// Steps
    pub steps: Vec<TestStep>,
    /// Expected result
    pub expected: TestExpectation,
}

/// Test step
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestStep {
    /// Step description
    pub description: String,
    /// Action
    pub action: String,
    /// Selector/locator
    pub selector: Option<String>,
}

/// Test expectation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestExpectation {
    /// Expected outcome
    pub outcome: ExpectationOutcome,
    /// Description
    pub description: String,
}

/// Expectation outcome
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExpectationOutcome {
    Pass,
    Fail,
    NotApplicable,
}

/// Criterion metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CriterionMetadata {
    /// Tags
    pub tags: Vec<String>,
    /// Related criteria
    pub related: Vec<String>,
    /// Last updated
    pub last_updated: String,
    /// Author
    pub author: Option<String>,
}

/// Compliance report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceReport {
    /// Report ID
    pub id: String,
    /// Target
    pub target: CheckTarget,
    /// WCAG version
    pub version: WcagVersion,
    /// Target level
    pub target_level: ConformanceLevel,
    /// Results
    pub results: Vec<CriterionResult>,
    /// Summary
    pub summary: ComplianceSummary,
    /// Timestamp
    pub timestamp: u64,
    /// Metadata
    pub metadata: ReportMetadata,
}

/// Check target
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CheckTarget {
    /// Web page
    WebPage { url: String },
    /// Application
    Application { path: String },
    /// Screen region
    ScreenRegion { rectangle: Rectangle },
    /// Current focus
    CurrentFocus,
    /// Custom
    Custom { description: String, data: HashMap<String, String> },
}

/// Criterion result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CriterionResult {
    /// Criterion ID
    pub criterion_id: String,
    /// Result
    pub result: EvaluationResult,
    /// Evidence
    pub evidence: Vec<Evidence>,
    /// Notes
    pub notes: Vec<String>,
    /// Severity
    pub severity: Severity,
}

/// Evaluation result
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EvaluationResult {
    Pass,
    Fail,
    NotApplicable,
    CannotTell,
}

/// Evidence
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    /// Type
    pub evidence_type: EvidenceType,
    /// Description
    pub description: String,
    /// Data
    pub data: String,
    /// Location
    pub location: Option<Rectangle>,
}

/// Evidence type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EvidenceType {
    Screenshot,
    CodeSnippet,
    TextContent,
    AttributeValue,
    ComputedStyle,
    AriaAttribute,
    Other,
}

/// Compliance summary
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceSummary {
    /// Total criteria checked
    pub total: usize,
    /// Passed
    pub passed: usize,
    /// Failed
    pub failed: usize,
    /// Not applicable
    pub not_applicable: usize,
    /// Cannot tell
    pub cannot_tell: usize,
    /// Conformance achieved
    pub conformance: ConformanceAchieved,
    /// By principle
    pub by_principle: HashMap<Principle, PrincipleSummary>,
    /// By level
    pub by_level: HashMap<ConformanceLevel, LevelSummary>,
}

/// Conformance achieved
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConformanceAchieved {
    None,
    A,
    AA,
    AAA,
}

/// Principle summary
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrincipleSummary {
    /// Principle
    pub principle: Principle,
    /// Total
    pub total: usize,
    /// Passed
    pub passed: usize,
    /// Failed
    pub failed: usize,
}

/// Level summary
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelSummary {
    /// Level
    pub level: ConformanceLevel,
    /// Total
    pub total: usize,
    /// Passed
    pub passed: usize,
    /// Failed
    pub failed: usize,
}

/// Report metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportMetadata {
    /// Tool version
    pub tool_version: String,
    /// WCAG version
    pub wcag_version: WcagVersion,
    /// Target level
    pub target_level: ConformanceLevel,
    /// Generated by
    pub generated_by: String,
    /// Generation time
    pub generation_time: u64,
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

/// WCAG event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WcagEvent {
    /// Evaluation started
    EvaluationStarted { target: CheckTarget },
    /// Evaluation completed
    EvaluationCompleted { report: ComplianceReport },
    /// Criterion evaluated
    CriterionEvaluated { criterion: String, result: EvaluationResult },
    /// Violation found
    ViolationFound { criterion: String, severity: Severity },
    /// Settings changed
    SettingsChanged,
    /// Error occurred
    Error(String),
}

/// Keybinding for WCAG
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WcagKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: WcagActionHandler,
    /// Whether action is enabled
    pub enabled: bool,
}

/// Key combination
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyCombination {
    /// Modifiers
    pub modifiers: Vec<ModifierKey>,
    /// Main key
    pub key: Key,
}

/// Modifier key
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModifierKey {
    Ctrl,
    Shift,
    Alt,
    Super,
    Hyper,
    Meta,
}

/// Key
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    Char(char),
    F(u8),
    Special(SpecialKey),
}

/// Special key
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpecialKey {
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    Space,
    CapsLock,
    NumLock,
    ScrollLock,
    PrintScreen,
    Pause,
    Menu,
}

/// WCAG action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WcagActionHandler {
    RunFullCheck,
    RunQuickCheck,
    CheckCurrentFocus,
    CheckScreenRegion,
    OpenReport,
    ExportReport,
    ToggleAutoCheck,
    IncreaseSeverity,
    DecreaseSeverity,
    Custom(String),
}