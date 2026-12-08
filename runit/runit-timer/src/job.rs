//! Timer job execution

use crate::{TimerJob, JobConfig, JobStatus, JobExecution};
use runit_core::{Error, Result};
use std::sync::Arc;
use tokio::sync::RwLock;
use std::time::Duration;
use std::collections::HashMap;
use chrono::{DateTime, Utc};
use tracing::{debug, info, warn};

/// Timer job
#[derive(Debug, Clone)]
pub struct TimerJob {
    pub id: String,
    pub service: String,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub status: JobStatus,
    pub exit_code: Option<i32>,
    pub output: String,
    pub history: Vec<JobExecution>,
}

impl TimerJob {
    pub fn new(id: String, service: String, args: Vec<String>, env: HashMap<String, String>) -> Self {
        Self {
            id,
            service,
            args,
            env,
            created_at: Utc::now(),
            started_at: None,
            completed_at: None,
            status: JobStatus::Pending,
            exit_code: None,
            output: String::new(),
            history: Vec::new(),
        }
    }

    pub async fn execute(&mut self) {
        self.status = JobStatus::Running;
        self.started_at = Some(Utc::now());
        
        // Execute the service command
        let mut cmd = tokio::process::Command::new(&self.service);
        cmd.args(&self.args);
        
        for (k, v) in &self.env {
            cmd.env(k, v);
        }
        
        let output = cmd.output().await;
        
        self.completed_at = Some(Utc::now());
        
        match output {
            Ok(out) => {
                self.exit_code = out.status.code();
                self.output = String::from_utf8_lossy(&out.stdout).to_string();
                if !out.status.success() {
                    self.status = JobStatus::Failed;
                } else {
                    self.status = JobStatus::Completed;
                }
            }
            Err(e) => {
                self.status = JobStatus::Failed;
                self.output = e.to_string();
            }
        }
        
        // Add to history
        self.history.push(JobExecution {
            id: self.id.clone(),
            started_at: self.started_at.unwrap(),
            completed_at: self.completed_at.unwrap(),
            status: self.status,
            exit_code: self.exit_code,
            output: self.output.clone(),
        });
    }
}

/// Job configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct JobConfig {
    pub service: String,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
    pub timeout: Duration,
    pub retry: u32,
}

/// Job status
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum JobStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Timeout,
}

/// Job execution record
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct JobExecution {
    pub id: String,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
    pub status: JobStatus,
    pub exit_code: Option<i32>,
    pub output: String,
}