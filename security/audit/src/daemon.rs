use crate::common::types::*;
use crate::common::config::*;
use crate::common::error::*;
use crate::scanner::Scanner;
use crate::output::OutputGenerator;
use crate::remediation::RemediationEngine;
use crate::cve::CveManager;
use crate::compliance::{ComplianceManager, ComplianceReporter};
use anyhow::Result;
use std::path::PathBuf;
use std::time::Duration;
use tokio::signal;
use tracing::{info, warn, error};

pub struct AuditDaemon {
    config: AuditConfig,
    interval: Duration,
    cve_update_interval: Duration,
}

impl AuditDaemon {
    pub fn new(config: AuditConfig, interval_secs: u64, cve_update_interval_secs: u64) -> Self {
        Self {
            config,
            interval: Duration::from_secs(interval_secs),
            cve_update_interval: Duration::from_secs(cve_update_interval_secs),
        }
    }
    
    pub async fn run(&self) -> Result<()> {
        info!("Starting audit daemon with interval {}s", self.interval.as_secs());
        
        // Initial CVE update
        let mut cve_manager = CveManager::new(&self.config).await?;
        if let Err(e) = cve_manager.update().await {
            warn!("Initial CVE update failed: {}", e);
        }
        
        let mut last_cve_update = std::time::Instant::now();
        
        loop {
            // Check if we should update CVE database
            if last_cve_update.elapsed() >= self.cve_update_interval {
                info!("Updating CVE database");
                if let Err(e) = cve_manager.update().await {
                    warn!("CVE update failed: {}", e);
                }
                last_cve_update = std::time::Instant::now();
            }
            
            // Run audit
            info!("Running scheduled audit");
            if let Err(e) = self.run_audit_cycle(&cve_manager).await {
                error!("Audit cycle failed: {}", e);
            }
            
            // Wait for next interval or shutdown signal
            tokio::select! {
                _ = tokio::time::sleep(self.interval) => {
                    continue;
                }
                _ = signal::ctrl_c() => {
                    info!("Shutdown signal received");
                    break;
                }
            }
        }
        
        info!("Audit daemon stopped");
        Ok(())
    }
    
    async fn run_audit_cycle(&self, cve_manager: &CveManager) -> Result<()> {
        let scanner = Scanner::new(self.config.clone()).with_cve_db(cve_manager.database.clone());
        let mut report = scanner.run().await?;
        
        // Enrich with CVE data
        if let Err(e) = cve_manager.enrich_findings(&mut report.findings).await {
            warn!("Failed to enrich findings with CVE data: {}", e);
        }
        
        // Apply remediations
        let remediation_engine = RemediationEngine::new();
        for finding in &mut report.findings {
            remediation_engine.apply_remediation(finding);
        }
        
        // Generate compliance reports
        let compliance_manager = ComplianceManager::new();
        let compliance_reports = compliance_manager.generate_all_reports(&report.findings).await?;
        report.compliance = compliance_reports.iter()
            .map(|(fw, r)| (*fw, r.summary.clone()))
            .collect();
        
        // Generate output
        let output_generator = OutputGenerator::new(&self.config.output_dir, self.config.output_formats.clone());
        output_generator.generate(&report)?;
        
        // Generate compliance reports
        let compliance_reporter = ComplianceReporter::new(&self.config.output_dir);
        compliance_reporter.generate_all(&compliance_reports)?;
        
        // Alert on critical/high findings
        if report.summary.critical_findings > 0 || report.summary.high_findings > 0 {
            warn!("ALERT: {} critical and {} high findings detected!", 
                report.summary.critical_findings, report.summary.high_findings);
            // Here you could add notification logic (email, webhook, etc.)
        }
        
        info!("Audit cycle completed. Findings: {} critical, {} high, {} medium, {} low",
            report.summary.critical_findings,
            report.summary.high_findings,
            report.summary.medium_findings,
            report.summary.low_findings);
        
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    let subscriber = tracing_subscriber::FmtSubscriber::builder()
        .with_max_level(tracing::Level::INFO)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;
    
    // Load config from default location or use defaults
    let config = AuditConfig::default();
    
    // Daemon intervals (default: audit every hour, CVE update every 6 hours)
    let daemon = AuditDaemon::new(config, 3600, 21600);
    daemon.run().await
}