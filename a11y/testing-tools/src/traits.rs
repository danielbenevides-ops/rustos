//! Testing tools traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{TestingToolsEvent, TestingToolsStatus, TestingToolsKeybinding, KeyCombination, AccessibleObjectInfo, AccessibilityEvent, TestCase, TestSuite, TestExecutionResult, TestRun};

/// Testing tool trait
#[async_trait]
pub trait TestingTool: Send + Sync {
    /// Start the tool
    async fn start(&self) -> Result<()>;

    /// Stop the tool
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Get status
    async fn status(&self) -> TestingToolsStatus;

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(TestingToolsEvent) + Send + Sync>);

    /// Trigger keybinding action
    async fn trigger_action(&self, action_id: &str) -> Result<()>;
}

/// Accessibility inspector trait
#[async_trait]
pub trait AccessibilityInspector: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::InspectorConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Inspect object at path
    async fn inspect(&self, path: &str) -> Result<crate::types::AccessibleObjectInfo>;

    /// Inspect object at screen coordinates
    async fn inspect_at_point(&self, x: i32, y: i32) -> Result<crate::types::AccessibleObjectInfo>;

    /// Get focused object
    async fn get_focused(&self) -> Result<Option<crate::types::AccessibleObjectInfo>>;

    /// Refresh inspector
    async fn refresh(&self) -> Result<()>;

    /// Register inspection callback
    async fn on_inspect(&self, callback: Box<dyn Fn(crate::types::AccessibleObjectInfo) + Send + Sync>);
}

/// Event monitor trait
#[async_trait]
pub trait EventMonitor: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::EventMonitorConfig) -> Result<()>;

    /// Start monitoring
    async fn start(&self) -> Result<()>;

    /// Stop monitoring
    async fn stop(&self) -> Result<()>;

    /// Get captured events
    async fn events(&self) -> Vec<crate::types::AccessibilityEvent>;

    /// Clear events
    async fn clear(&self) -> Result<()>;

    /// Set filter
    async fn set_filter(&self, filter: EventFilter) -> Result<()>;

    /// Register event callback
    async fn on_event(&self, callback: Box<dyn Fn(crate::types::AccessibilityEvent) + Send + Sync>);
}

/// Event filter
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventFilter {
    /// Event types to include
    pub include_types: Vec<String>,
    /// Event types to exclude
    pub exclude_types: Vec<String>,
    /// Application filter
    pub app_filter: Option<String>,
    /// Object path filter
    pub path_filter: Option<String>,
}

/// Tree inspector trait
#[async_trait]
pub trait TreeInspector: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::TreeInspectorConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Get accessibility tree
    async fn get_tree(&self, root: Option<&str>) -> Result<AccessibilityTree>;

    /// Get subtree
    async fn get_subtree(&self, path: &str, depth: usize) -> Result<AccessibilityTree>;

    /// Find object
    async fn find_object(&self, criteria: FindCriteria) -> Result<Vec<String>>;
}

/// Accessibility tree node
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibilityTree {
    /// Root path
    pub root: String,
    /// Nodes
    pub nodes: HashMap<String, TreeNode>,
}

/// Tree node
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeNode {
    /// Object path
    pub path: String,
    /// Object info
    pub info: crate::types::AccessibleObjectInfo,
    /// Children paths
    pub children: Vec<String>,
    /// Expanded
    pub expanded: bool,
}

/// Find criteria
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FindCriteria {
    /// Name contains
    pub name_contains: Option<String>,
    /// Role equals
    pub role: Option<String>,
    /// State includes
    pub state: Option<String>,
    /// Attribute
    pub attribute: Option<(String, String)>,
    /// Max results
    pub max_results: Option<usize>,
}

/// Automated testing trait
#[async_trait]
pub trait AutomatedTesting: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::AutomatedTestingConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Load test suite
    async fn load_suite(&self, path: &str) -> Result<TestSuite>;

    /// Run test suite
    async fn run_suite(&self, suite: TestSuite) -> Result<TestRun>;

    /// Run single test
    async fn run_test(&self, test: TestCase) -> Result<TestExecutionResult>;

    /// Get test results
    async fn get_results(&self, run_id: &str) -> Result<TestRun>;

    /// Export results
    async fn export_results(&self, run_id: &str, format: crate::config::ReportFormat) -> Result<String>;
}