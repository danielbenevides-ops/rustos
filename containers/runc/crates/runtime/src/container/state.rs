//! Container state persistence

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::SystemTime;
use oci_spec::runtime::Spec;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerState {
    pub id: String,
    pub bundle: PathBuf,
    pub spec: Spec,
    pub status: ContainerStatus,
    pub pid: Option<u32>,
    pub created_at: SystemTime,
    pub started_at: Option<SystemTime>,
    pub finished_at: Option<SystemTime>,
    pub exit_code: Option<i32>,
    pub exec_instances: Vec<ExecInstanceState>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ContainerStatus {
    Created,
    Running,
    Stopped,
    Paused,
    Checkpointed,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecInstanceState {
    pub id: String,
    pub pid: Option<u32>,
    pub status: ExecStatus,
    pub exit_code: Option<i32>,
    pub created_at: SystemTime,
    pub started_at: Option<SystemTime>,
    pub finished_at: Option<SystemTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ExecStatus {
    Created,
    Running,
    Stopped,
    Error,
}

impl ContainerState {
    pub fn save(&self, path: &PathBuf) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)
    }
    
    pub fn load(path: &PathBuf) -> std::io::Result<Self> {
        let json = std::fs::read_to_string(path)?;
        serde_json::from_str(&json).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    
    #[test]
    fn test_state_serialization() {
        let temp_dir = TempDir::new().unwrap();
        let state_path = temp_dir.path().join("state.json");
        
        let state = ContainerState {
            id: "test".to_string(),
            bundle: PathBuf::from("/tmp/test"),
            spec: Spec::default(),
            status: ContainerStatus::Created,
            pid: None,
            created_at: SystemTime::now(),
            started_at: None,
            finished_at: None,
            exit_code: None,
            exec_instances: vec![],
        };
        
        state.save(&state_path).unwrap();
        let loaded = ContainerState::load(&state_path).unwrap();
        
        assert_eq!(loaded.id, state.id);
        assert_eq!(loaded.status, state.status);
    }
}