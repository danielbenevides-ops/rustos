//! Testing tools types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::types::{Point, Rectangle, AccessibleRole, AccessibleState, AccessibleRelation};

/// Accessible object info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibleObjectInfo {
    /// Object path
    pub path: String,
    /// Object name
    pub name: Option<String>,
    /// Object description
    pub description: Option<String>,
    /// Object role
    pub role: AccessibleRole,
    /// Object states
    pub states: Vec<AccessibleState>,
    /// Object relations
    pub relations: Vec<AccessibleRelation>,
    /// Bounding rectangle
    pub bounds: Option<Rectangle>,
    /// Parent path
    pub parent: Option<String>,
    /// Children paths
    pub children: Vec<String>,
    /// Application name
    pub application: Option<String>,
    /// Window title
    pub window_title: Option<String>,
    /// Attributes
    pub attributes: HashMap<String, String>,
}

/// Accessibility event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibilityEvent {
    /// Event type
    pub event_type: String,
    /// Object path
    pub object_path: String,
    /// Event detail
    pub detail: Option<String>,
    /// Timestamp
    pub timestamp: u64,
    /// Source application
    pub application: Option<String>,
    /// Event data
    pub data: HashMap<String, String>,
}

/// Test case
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCase {
    /// Test ID
    pub id: String,
    /// Test name
    pub name: String,
    /// Test description
    pub description: String,
    /// Test category
    pub category: TestCategory,
    /// Test steps
    pub steps: Vec<TestStep>,
    /// Expected result
    pub expected: TestResult,
    /// Tags
    pub tags: Vec<String>,
}

/// Test category
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TestCategory {
    /// WCAG compliance
    Wcag,
    /// Keyboard navigation
    Keyboard,
    /// Screen reader
    ScreenReader,
    /// Magnification
    Magnification,
    /// Color contrast
    Contrast,
    /// Focus management
    Focus,
    /// ARIA
    Aria,
    /// Custom
    Custom,
}

/// Test step
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestStep {
    /// Step description
    pub description: String,
    /// Action to perform
    pub action: TestAction,
    /// Expected outcome
    pub expected: String,
}

/// Test action
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TestAction {
    /// Navigate to object
    Navigate { path: String },
    /// Click object
    Click { path: String },
    /// Press key
    PressKey { key: String, modifiers: Vec<String> },
    /// Type text
    TypeText { text: String },
    /// Wait
    Wait { ms: u32 },
    /// Check property
    CheckProperty { path: String, property: String, value: String },
    /// Check state
    CheckState { path: String, state: String },
    /// Check role
    CheckRole { path: String, role: String },
    /// Custom action
    Custom { action: String, params: HashMap<String, String> },
}

/// Test result
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestResult {
    Pass,
    Fail,
    Skip,
    Error,
}

/// Test execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestExecutionResult {
    /// Test case ID
    pub test_id: String,
    /// Result
    pub result: TestResult,
    /// Duration (ms)
    pub duration: u64,
    /// Error message
    pub error: Option<String>,
    /// Step results
    pub steps: Vec<TestStepResult>,
    /// Timestamp
    pub timestamp: u64,
}

/// Test step result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestStepResult {
    /// Step index
    pub step: usize,
    /// Result
    pub result: TestResult,
    /// Actual value
    pub actual: Option<String>,
    /// Error message
    pub error: Option<String>,
    /// Duration (ms)
    pub duration: u64,
}

/// Test suite
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestSuite {
    /// Suite ID
    pub id: String,
    /// Suite name
    pub name: String,
    /// Description
    pub description: String,
    /// Test cases
    pub tests: Vec<TestCase>,
}

/// Test run
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestRun {
    /// Run ID
    pub id: String,
    /// Suite ID
    pub suite_id: String,
    /// Start time
    pub start_time: u64,
    /// End time
    pub end_time: Option<u64>,
    /// Results
    pub results: Vec<TestExecutionResult>,
    /// Summary
    pub summary: TestSummary,
}

/// Test summary
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestSummary {
    /// Total tests
    pub total: usize,
    /// Passed
    pub passed: usize,
    /// Failed
    pub failed: usize,
    /// Skipped
    pub skipped: usize,
    /// Errors
    pub errors: usize,
}

/// Testing tools status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestingToolsStatus {
    /// Whether running
    pub running: bool,
    /// Inspector active
    pub inspector_active: bool,
    /// Event monitor active
    pub event_monitor_active: bool,
    /// Tree inspector active
    pub tree_inspector_active: bool,
    /// Current test run
    pub current_test_run: Option<String>,
    /// Events captured
    pub events_captured: usize,
}

/// Testing tools event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TestingToolsEvent {
    /// Object inspected
    ObjectInspected { object: AccessibleObjectInfo },
    /// Event captured
    EventCaptured { event: AccessibilityEvent },
    /// Test started
    TestStarted { test_id: String },
    /// Test completed
    TestCompleted { result: TestExecutionResult },
    /// Test suite completed
    TestSuiteCompleted { run: TestRun },
    /// Settings changed
    SettingsChanged,
    /// Error occurred
    Error(String),
}

/// Keybinding for testing tools
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestingToolsKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: TestingToolsActionHandler,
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

/// Testing tools action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TestingToolsActionHandler {
    ToggleInspector,
    ShowInspector,
    HideInspector,
    ToggleEventMonitor,
    StartEventMonitor,
    StopEventMonitor,
    ToggleTreeInspector,
    RunTestSuite(String),
    StopTestSuite,
    ExportResults,
    ClearEvents,
    RefreshInspector,
    Custom(String),
}