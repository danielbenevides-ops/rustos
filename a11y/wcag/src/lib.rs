//! RustOS WCAG Compliance Checklist
//!
//! WCAG 2.1/2.2 compliance checking for RustOS accessibility.

pub mod config;
pub mod checklist;
pub mod criteria;
pub mod evaluator;
pub mod reporter;
pub mod traits;
pub mod types;

pub use config::WcagConfig;
pub use traits::{WcagChecker, WcagEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main WCAG compliance service
pub struct WcagService {
    config: Arc<RwLock<WcagConfig>>,
    context: Option<Arc<A11yContext>>,
    checklist: Arc<checklist::WcagChecklist>,
    evaluator: Arc<evaluator::WcagEvaluator>,
    reporter: Arc<reporter::WcagReporter>,
    running: Arc<RwLock<bool>>,
}

impl WcagService {
    /// Create a new WCAG service
    pub async fn new(config: WcagConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let checklist = Arc::new(checklist::WcagChecklist::new());
        let evaluator = Arc::new(evaluator::WcagEvaluator::new(checklist.clone()));
        let reporter = Arc::new(reporter::WcagReporter::new());

        Ok(Self {
            config,
            context,
            checklist,
            evaluator,
            reporter,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize checklist
        self.checklist.initialize(&cfg.checklist).await?;

        // Initialize evaluator
        self.evaluator.initialize(&cfg.evaluator).await?;

        // Initialize reporter
        self.reporter.initialize(&cfg.reporter).await?;

        Ok(())
    }

    /// Start the service
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.checklist.start().await?;
        self.evaluator.start().await?;
        self.reporter.start().await?;

        info!("WCAG compliance service started");
        Ok(())
    }

    /// Stop the service
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        self.reporter.stop().await?;
        self.evaluator.stop().await?;
        self.checklist.stop().await?;

        info!("WCAG compliance service stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Run compliance check
    pub async fn check_compliance(&self, target: CheckTarget) -> Result<ComplianceReport> {
        self.evaluator.evaluate(target).await
    }

    /// Get checklist
    pub fn checklist(&self) -> Arc<checklist::WcagChecklist> {
        self.checklist.clone()
    }
}

impl Drop for WcagService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}