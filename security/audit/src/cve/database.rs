use crate::common::types::*;
use crate::common::error::*;
use anyhow::Result;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CveDatabase {
    #[serde(skip)]
    path: String,
    #[serde(skip)]
    conn: Option<Arc<RwLock<rusqlite::Connection>>>,
    pub last_updated: DateTime<Utc>,
    #[serde(skip)]
    entries: HashMap<String, CveEntry>,
}

impl CveDatabase {
    pub async fn new(path: &str) -> Result<Self> {
        let path_buf = Path::new(path);
        if let Some(parent) = path_buf.parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        let conn = rusqlite::Connection::open(path)?;
        
        // Create tables
        conn.execute(
            "CREATE TABLE IF NOT EXISTS cves (
                id TEXT PRIMARY KEY,
                description TEXT,
                severity TEXT,
                cvss_score REAL,
                cvss_vector TEXT,
                affected_packages TEXT,
                fixed_versions TEXT,
                references TEXT,
                published TEXT,
                modified TEXT
            )",
            [],
        )?;
        
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_cve_severity ON cves(severity)",
            [],
        )?;
        
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_cve_package ON cves(affected_packages)",
            [],
        )?;
        
        let mut db = Self {
            path: path.to_string(),
            conn: Some(Arc::new(RwLock::new(conn))),
            last_updated: Utc::now(),
            entries: HashMap::new(),
        };
        
        db.load().await?;
        Ok(db)
    }
    
    async fn load(&mut self) -> Result<()> {
        if let Some(conn) = &self.conn {
            let conn = conn.read().await;
            let mut stmt = conn.prepare("SELECT id, description, severity, cvss_score, cvss_vector, affected_packages, fixed_versions, references, published, modified FROM cves")?;
            
            let rows = stmt.query_map([], |row| {
                Ok(CveEntry {
                    id: row.get(0)?,
                    description: row.get(1)?,
                    severity: serde_json::from_str(&row.get::<_, String>(2)?).unwrap_or(Severity::Medium),
                    cvss_score: row.get(3)?,
                    cvss_vector: row.get(4)?,
                    affected_packages: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
                    fixed_versions: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or_default(),
                    references: serde_json::from_str(&row.get::<_, String>(7)?).unwrap_or_default(),
                    published: chrono::DateTime::parse_from_rfc3339(&row.get::<_, String>(8)?).map(|dt| dt.with_timezone(&Utc)).unwrap_or_else(|_| Utc::now()),
                    modified: chrono::DateTime::parse_from_rfc3339(&row.get::<_, String>(9)?).map(|dt| dt.with_timezone(&Utc)).unwrap_or_else(|_| Utc::now()),
                })
            })?;
            
            for row in rows {
                let entry = row?;
                self.entries.insert(entry.id.clone(), entry);
            }
        }
        Ok(())
    }
    
    pub async fn import(&mut self, entries: Vec<CveEntry>) -> Result<()> {
        if let Some(conn) = &self.conn {
            let mut conn = conn.write().await;
            let tx = conn.transaction()?;
            
            for entry in &entries {
                tx.execute(
                    "INSERT OR REPLACE INTO cves (id, description, severity, cvss_score, cvss_vector, affected_packages, fixed_versions, references, published, modified) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    rusqlite::params![
                        &entry.id,
                        &entry.description,
                        &serde_json::to_string(&entry.severity)?,
                        &entry.cvss_score,
                        &entry.cvss_vector,
                        &serde_json::to_string(&entry.affected_packages)?,
                        &serde_json::to_string(&entry.fixed_versions)?,
                        &serde_json::to_string(&entry.references)?,
                        &entry.published.to_rfc3339(),
                        &entry.modified.to_rfc3339(),
                    ],
                )?;
                self.entries.insert(entry.id.clone(), entry.clone());
            }
            
            tx.commit()?;
            self.last_updated = Utc::now();
        }
        Ok(())
    }
    
    pub async fn get(&self, cve_id: &str) -> Result<Option<CveEntry>> {
        Ok(self.entries.get(cve_id).cloned())
    }
    
    pub async fn search(&self, query: &str) -> Result<Vec<CveEntry>> {
        let query_lower = query.to_lowercase();
        let mut results = Vec::new();
        
        for entry in self.entries.values() {
            if entry.id.to_lowercase().contains(&query_lower)
                || entry.description.to_lowercase().contains(&query_lower)
                || entry.affected_packages.iter().any(|p| p.to_lowercase().contains(&query_lower))
            {
                results.push(entry.clone());
            }
        }
        
        results.sort_by(|a, b| b.published.cmp(&a.published));
        Ok(results)
    }
    
    pub async fn get_by_package(&self, package: &str) -> Result<Vec<CveEntry>> {
        let package_lower = package.to_lowercase();
        let mut results = Vec::new();
        
        for entry in self.entries.values() {
            if entry.affected_packages.iter().any(|p| p.to_lowercase().contains(&package_lower)) {
                results.push(entry.clone());
            }
        }
        
        results.sort_by(|a, b| b.cvss_score.unwrap_or(0.0).partial_cmp(&a.cvss_score.unwrap_or(0.0)).unwrap());
        Ok(results)
    }
    
    pub fn stats(&self) -> DatabaseStats {
        let mut by_severity = HashMap::new();
        for entry in self.entries.values() {
            *by_severity.entry(entry.severity).or_insert(0) += 1;
        }
        
        DatabaseStats {
            total_entries: self.entries.len(),
            by_severity,
            last_updated: self.last_updated,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseStats {
    pub total_entries: usize,
    pub by_severity: HashMap<Severity, usize>,
    pub last_updated: DateTime<Utc>,
}