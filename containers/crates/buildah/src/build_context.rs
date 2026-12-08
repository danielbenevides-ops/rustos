//! Build context for containerfile execution

use std::path::PathBuf;
use crate::containerfile::{Containerfile, Step};

/// Build context
pub struct BuildContext {
    pub work_dir: PathBuf,
    pub base_image: String,
    pub steps: Vec<Step>,
    pub current_layer: usize,
    pub environment: std::collections::HashMap<String, String>,
}

impl BuildContext {
    pub fn new(work_dir: PathBuf, containerfile: &Containerfile) -> Self {
        Self {
            work_dir,
            base_image: containerfile.base_image.clone(),
            steps: containerfile.steps.clone(),
            current_layer: 0,
            environment: std::collections::HashMap::new(),
        }
    }

    /// Get next step
    pub fn next_step(&mut self) -> Option<&Step> {
        if self.current_layer < self.steps.len() {
            let step = &self.steps[self.current_layer];
            self.current_layer += 1;
            Some(step)
        } else {
            None
        }
    }

    /// Get layer directory
    pub fn layer_dir(&self, layer: usize) -> PathBuf {
        self.work_dir.join("layers").join(layer.to_string())
    }

    /// Get rootfs directory
    pub fn rootfs_dir(&self) -> PathBuf {
        self.work_dir.join("rootfs")
    }

    /// Set environment variable
    pub fn set_env(&mut self, key: String, value: String) {
        self.environment.insert(key, value);
    }

    /// Get environment variable
    pub fn get_env(&self, key: &str) -> Option<&String> {
        self.environment.get(key)
    }
}

/// Build step executor
pub struct StepExecutor {
    context: BuildContext,
}

impl StepExecutor {
    pub fn new(context: BuildContext) -> Self {
        Self { context }
    }

    /// Execute all steps
    pub async fn execute(&mut self) -> anyhow::Result<()> {
        while let Some(step) = self.context.next_step() {
            self.execute_step(step).await?;
        }
        Ok(())
    }

    async fn execute_step(&mut self, step: &Step) -> anyhow::Result<()> {
        match step {
            Step::From(base) => {
                // Base image handling would pull/extract base
                self.context.base_image = base.clone();
            }
            Step::Install(pkgs) => {
                // Package installation would use xbps
                for pkg in pkgs {
                    println!("Installing: {}", pkg);
                }
            }
            Step::Run(cmd) => {
                // Execute command in build container
                println!("Running: {:?}", cmd);
            }
            Step::Cmd(cmd) => {
                // Set default command
            }
            Step::Entrypoint(cmd) => {
                // Set entrypoint
            }
            Step::Env(env) => {
                for (k, v) in env {
                    self.context.set_env(k.clone(), v.clone());
                }
            }
            Step::Expose(ports) => {
                // Record exposed ports
            }
            Step::Volume(vols) => {
                // Record volumes
            }
            Step::Workdir(dir) => {
                // Set working directory
            }
            Step::User(user) => {
                // Set user
            }
            Step::Label(labels) => {
                // Record labels
            }
            Step::RunitService(svc) => {
                // Record runit service
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_build_context() {
        let cf = crate::containerfile::Containerfile {
            base_image: "test".to_string(),
            steps: vec![],
        };
        
        let ctx = BuildContext::new("/tmp".into(), &cf);
        assert_eq!(ctx.base_image, "test");
    }
}