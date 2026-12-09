//! Progress reporting for installer.

use portable_core::{InstallProgress, InstallStage};
use std::sync::Arc;
use std::time::Instant;

/// Progress reporter trait
pub trait ProgressReporter: Send + Sync {
    fn report(&self, progress: &InstallProgress);
    fn set_stage(&self, stage: InstallStage);
    fn increment_files(&self);
    fn increment_bytes(&self, bytes: u64);
    fn set_current_file(&self, file: String);
    fn finish(&self, success: bool, message: Option<String>);
}

/// Console progress reporter with progress bar
pub struct ConsoleProgressReporter {
    use_colors: bool,
    show_speed: bool,
    start_time: Instant,
    stage_start_time: Instant,
    last_update: Instant,
    multi_progress: Option<indicatif::MultiProgress>,
}

impl ConsoleProgressReporter {
    pub fn new(use_colors: bool) -> Self {
        Self {
            use_colors,
            show_speed: true,
            start_time: Instant::now(),
            stage_start_time: Instant::now(),
            last_update: Instant::now(),
            multi_progress: None,
        }
    }

    pub fn with_speed(mut self, show: bool) -> Self {
        self.show_speed = show;
        self
    }

    pub fn with_multi_progress(mut self, mp: indicatif::MultiProgress) -> Self {
        self.multi_progress = Some(mp);
        self
    }
}

impl ProgressReporter for ConsoleProgressReporter {
    fn report(&self, progress: &InstallProgress) {
        let percent = if progress.total_bytes > 0 {
            (progress.processed_bytes as f64 / progress.total_bytes as f64 * 100.0) as u32
        } else {
            0
        };

        let elapsed = self.start_time.elapsed();
        let stage_elapsed = self.stage_start_time.elapsed();
        
        let speed = if elapsed.as_secs_f64() > 0.0 {
            progress.processed_bytes as f64 / elapsed.as_secs_f64()
        } else {
            0.0
        };

        let eta = if speed > 0.0 && progress.total_bytes > progress.processed_bytes {
            (progress.total_bytes - progress.processed_bytes) as f64 / speed
        } else {
            0.0
        };

        let bar_width = 40;
        let filled = (bar_width * percent / 100) as usize;
        let bar = "█".repeat(filled) + &"░".repeat(bar_width - filled);
        
        let file_info = progress.current_file.as_deref().unwrap_or("");
        
        let speed_str = if self.show_speed && speed > 0.0 {
            format!(" {:.1}/s", format_bytes(speed))
        } else {
            String::new()
        };

        let eta_str = if self.show_speed && eta > 0.0 {
            format!(" ETA: {:.0}s", eta)
        } else {
            String::new()
        };

        if self.use_colors {
            println!(
                "\r\x1b[2K[{}] {}% {} ({}/{}) {}{}{}",
                bar, percent, format!("{:?}", progress.stage),
                progress.files_processed, progress.files_total,
                file_info, speed_str, eta_str
            );
        } else {
            println!(
                "\r[{}] {}% {} ({}/{}) {}{}{}",
                bar, percent, format!("{:?}", progress.stage),
                progress.files_processed, progress.files_total,
                file_info, speed_str, eta_str
            );
        }
    }

    fn set_stage(&self, stage: InstallStage) {
        self.stage_start_time = Instant::now();
        if self.use_colors {
            println!("\n\x1b[1;36mStage: {:?}\x1b[0m", stage);
        } else {
            println!("\nStage: {:?}", stage);
        }
    }

    fn increment_files(&self) {}

    fn increment_bytes(&self, _bytes: u64) {}

    fn set_current_file(&self, file: String) {
        if self.use_colors {
            println!("  \x1b[33mInstalling:\x1b[0m {}", file);
        } else {
            println!("  Installing: {}", file);
        }
    }

    fn finish(&self, success: bool, message: Option<String>) {
        let elapsed = self.start_time.elapsed();
        
        if success {
            if self.use_colors {
                println!("\n\x1b[1;32m✓ Installation complete in {:.1}s\x1b[0m", elapsed.as_secs_f64());
            } else {
                println!("\n✓ Installation complete in {:.1}s", elapsed.as_secs_f64());
            }
        } else {
            if self.use_colors {
                println!("\n\x1b[1;31m✗ Installation failed: {}\x1b[0m", message.unwrap_or_default());
            } else {
                println!("\n✗ Installation failed: {}", message.unwrap_or_default());
            }
        }
    }
}

/// Silent progress reporter (no output)
pub struct SilentProgressReporter;

impl ProgressReporter for SilentProgressReporter {
    fn report(&self, _progress: &InstallProgress) {}
    fn set_stage(&self, _stage: InstallStage) {}
    fn increment_files(&self) {}
    fn increment_bytes(&self, _bytes: u64) {}
    fn set_current_file(&self, _file: String) {}
    fn finish(&self, _success: bool, _message: Option<String>) {}
}

/// JSON progress reporter (for machine parsing)
pub struct JsonProgressReporter {
    start_time: Instant,
}

impl JsonProgressReporter {
    pub fn new() -> Self {
        Self {
            start_time: Instant::now(),
        }
    }
}

impl ProgressReporter for JsonProgressReporter {
    fn report(&self, progress: &InstallProgress) {
        let percent = if progress.total_bytes > 0 {
            (progress.processed_bytes as f64 / progress.total_bytes as f64 * 100.0) as u32
        } else {
            0
        };

        let elapsed = self.start_time.elapsed();
        
        let json = serde_json::json!({
            "stage": format!("{:?}", progress.stage),
            "percent": percent,
            "files_processed": progress.files_processed,
            "files_total": progress.files_total,
            "bytes_processed": progress.processed_bytes,
            "bytes_total": progress.total_bytes,
            "current_file": progress.current_file,
            "elapsed_seconds": elapsed.as_secs_f64(),
        });
        
        println!("{}", json);
    }

    fn set_stage(&self, stage: InstallStage) {
        let json = serde_json::json!({
            "type": "stage_change",
            "stage": format!("{:?}", stage),
        });
        println!("{}", json);
    }

    fn increment_files(&self) {}
    fn increment_bytes(&self, _bytes: u64) {}

    fn set_current_file(&self, file: String) {
        let json = serde_json::json!({
            "type": "file_change",
            "file": file,
        });
        println!("{}", json);
    }

    fn finish(&self, success: bool, message: Option<String>) {
        let elapsed = self.start_time.elapsed();
        let json = serde_json::json!({
            "type": "finished",
            "success": success,
            "message": message,
            "elapsed_seconds": elapsed.as_secs_f64(),
        });
        println!("{}", json);
    }
}

/// Progress stage with more detail
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProgressStage {
    Initializing,
    Verifying,
    Downloading,
    Extracting,
    InstallingFiles,
    RunningPreInstallHooks,
    RunningPostInstallHooks,
    ConfiguringSandbox,
    ConfiguringDesktop,
    UpdatingDatabases,
    Finalizing,
    Complete,
    Failed,
}

impl From<InstallStage> for ProgressStage {
    fn from(stage: InstallStage) -> Self {
        match stage {
            InstallStage::Initializing => ProgressStage::Initializing,
            InstallStage::Verifying => ProgressStage::Verifying,
            InstallStage::Extracting => ProgressStage::Extracting,
            InstallStage::InstallingFiles => ProgressStage::InstallingFiles,
            InstallStage::RunningPreInstallHooks => ProgressStage::RunningPreInstallHooks,
            InstallStage::RunningPostInstallHooks => ProgressStage::RunningPostInstallHooks,
            InstallStage::ConfiguringSandbox => ProgressStage::ConfiguringSandbox,
            InstallStage::ConfiguringDesktop => ProgressStage::ConfiguringDesktop,
            InstallStage::UpdatingDatabases => ProgressStage::UpdatingDatabases,
            InstallStage::Finalizing => ProgressStage::Finalizing,
            InstallStage::Complete => ProgressStage::Complete,
            InstallStage::Failed => ProgressStage::Failed,
        }
    }
}

/// Multi-progress reporter for parallel operations
pub struct MultiProgressReporter {
    reporters: Vec<Arc<dyn ProgressReporter>>,
}

impl MultiProgressReporter {
    pub fn new() -> Self {
        Self {
            reporters: Vec::new(),
        }
    }

    pub fn add_reporter(&mut self, reporter: Arc<dyn ProgressReporter>) {
        self.reporters.push(reporter);
    }
}

impl ProgressReporter for MultiProgressReporter {
    fn report(&self, progress: &InstallProgress) {
        for reporter in &self.reporters {
            reporter.report(progress);
        }
    }

    fn set_stage(&self, stage: InstallStage) {
        for reporter in &self.reporters {
            reporter.set_stage(stage);
        }
    }

    fn increment_files(&self) {
        for reporter in &self.reporters {
            reporter.increment_files();
        }
    }

    fn increment_bytes(&self, bytes: u64) {
        for reporter in &self.reporters {
            reporter.increment_bytes(bytes);
        }
    }

    fn set_current_file(&self, file: String) {
        for reporter in &self.reporters {
            reporter.set_current_file(file.clone());
        }
    }

    fn finish(&self, success: bool, message: Option<String>) {
        for reporter in &self.reporters {
            reporter.finish(success, message.clone());
        }
    }
}

/// Format bytes as human-readable string
fn format_bytes(bytes: f64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes;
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

/// Progress tracker for manual progress updates
pub struct ProgressTracker {
    progress: InstallProgress,
    reporter: Arc<dyn ProgressReporter>,
}

impl ProgressTracker {
    pub fn new(total_bytes: u64, total_files: usize, reporter: Arc<dyn ProgressReporter>) -> Self {
        Self {
            progress: InstallProgress {
                stage: InstallStage::Initializing,
                total_bytes,
                processed_bytes: 0,
                current_file: None,
                files_total: total_files,
                files_processed: 0,
                start_time: chrono::Utc::now(),
                stage_start_time: chrono::Utc::now(),
            },
            reporter,
        }
    }

    pub fn set_stage(&mut self, stage: InstallStage) {
        self.progress.stage = stage;
        self.progress.stage_start_time = chrono::Utc::now();
        self.reporter.set_stage(stage);
    }

    pub fn set_file(&mut self, file: String) {
        self.progress.current_file = Some(file.clone());
        self.reporter.set_current_file(file);
    }

    pub fn add_bytes(&mut self, bytes: u64) {
        self.progress.processed_bytes += bytes;
        self.reporter.increment_bytes(bytes);
    }

    pub fn add_file(&mut self) {
        self.progress.files_processed += 1;
        self.reporter.increment_files();
    }

    pub fn update(&mut self) {
        self.reporter.report(&self.progress);
    }

    pub fn finish(&self, success: bool, message: Option<String>) {
        self.reporter.finish(success, message);
    }

    pub fn progress(&self) -> &InstallProgress {
        &self.progress
    }
}