pub mod database;
pub mod matcher;
pub mod nvd;
pub mod osv;

use crate::common::types::*;
use crate::common::error::*;
use crate::common::utils::*;
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use chrono::{DateTime, Utc, Duration};

pub struct CveManager {
    database: database::CveDatabase,
    matcher: matcher::CveMatcher,
}

impl CveManager {
    pub async fn new(config: &AuditConfig) -> Result<Self> {
        let db_path = config.cve_db_path.clone()
            .unwrap_or_else(|| dirs::cache_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("rustos-audit")
                .join("cve.db")
                .to_string_lossy()
                .to_string());
        
        let database = database::CveDatabase::new(&db_path).await?;
        let matcher = matcher::CveMatcher::new(Arc::new(database.clone()));
        
        Ok(Self { database, matcher })
    }
    
    pub async fn update(&mut self) -> Result<()> {
        // Update from NVD
        let nvd_client = nvd::NvdClient::new();
        let nvd_cves = nvd_client.fetch_recent().await?;
        self.database.import(nvd_cves).await?;
        
        // Update from OSV
        let osv_client = osv::OsvClient::new();
        let osv_cves = osv_client.fetch_recent().await?;
        self.database.import(osv_cves).await?;
        
        Ok(())
    }
    
    pub async fn enrich_findings(&self, findings: &mut [Finding]) -> Result<()> {
        for finding in findings {
            // Match CVEs based on check category and description
            let cves = self.matcher.match_finding(finding).await?;
            finding.cve_ids = cves.iter().map(|c| c.id.clone()).collect();
        }
        Ok(())
    }
    
    pub async fn get_cve(&self, cve_id: &str) -> Result<Option<CveEntry>> {
        self.database.get(cve_id).await
    }
    
    pub async fn search(&self, query: &str) -> Result<Vec<CveEntry>> {
        self.database.search(query).await
    }
}

impl Default for CveManager {
    fn default() -> Self {
        // This won't work without async, but provides a default for struct initialization
        panic!("CveManager must be created with new()")
    }
}

// Re-export for convenience
pub use database::CveDatabase;
pub use matcher::CveMatcher;
pub use nvd::NvdClient;
pub use osv::OsvClient;