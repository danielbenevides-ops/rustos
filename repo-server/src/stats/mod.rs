use crate::config::StatsConfig;
use crate::database::Database;
use crate::error::{RepoError, Result};
use chrono::{DateTime, Utc, Duration};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration as TokioDuration};
use tracing::info;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct DownloadStat {
    pub id: i64,
    pub package_name: String,
    pub package_version: String,
    pub architecture: String,
    pub component: String,
    pub client_ip: String,
    pub user_agent: Option<String>,
    pub bytes_sent: u64,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct SearchStat {
    pub id: i64,
    pub query: String,
    pub client_ip: String,
    pub results_count: usize,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackagePopularity {
    pub package_name: String,
    pub download_count: u64,
    pub unique_ips: u64,
    pub last_downloaded: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryStats {
    pub total_packages: u64,
    pub total_downloads: u64,
    pub total_searches: u64,
    pub unique_visitors: u64,
    pub popular_packages: Vec<PackagePopularity>,
    pub downloads_by_arch: HashMap<String, u64>,
    pub downloads_by_component: HashMap<String, u64>,
    pub bandwidth_used: u64,
    pub period_start: DateTime<Utc>,
    pub period_end: DateTime<Utc>,
}

pub struct StatsManager {
    pub config: StatsConfig,
    db: Arc<Database>,
    pending_downloads: Arc<RwLock<Vec<DownloadStat>>>,
    pending_searches: Arc<RwLock<Vec<SearchStat>>>,
}

impl StatsManager {
    pub fn new(config: StatsConfig, db: Arc<Database>) -> Self {
        Self {
            config,
            db,
            pending_downloads: Arc::new(RwLock::new(Vec::new())),
            pending_searches: Arc::new(RwLock::new(Vec::new())),
        }
    }

    pub async fn init(&self) -> Result<()> {
        if !self.config.enabled {
            return Ok(());
        }

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS download_stats (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_name TEXT NOT NULL,
                package_version TEXT NOT NULL,
                architecture TEXT NOT NULL,
                component TEXT NOT NULL,
                client_ip TEXT NOT NULL,
                user_agent TEXT,
                bytes_sent INTEGER NOT NULL,
                timestamp DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
            )
            "#,
        )
        .execute(self.db.pool())
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS search_stats (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                query TEXT NOT NULL,
                client_ip TEXT NOT NULL,
                results_count INTEGER NOT NULL,
                timestamp DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
            )
            "#,
        )
        .execute(self.db.pool())
        .await?;

        sqlx::query("CREATE INDEX IF NOT EXISTS idx_download_stats_package ON download_stats(package_name)").execute(self.db.pool()).await?;
        sqlx::query("CREATE INDEX IF NOT EXISTS idx_download_stats_timestamp ON download_stats(timestamp)").execute(self.db.pool()).await?;
        sqlx::query("CREATE INDEX IF NOT EXISTS idx_search_stats_timestamp ON search_stats(timestamp)").execute(self.db.pool()).await?;

        Ok(())
    }

    pub async fn record_download(&self, stat: DownloadStat) -> Result<()> {
        if !self.config.enabled || !self.config.track_downloads {
            return Ok(());
        }

        let mut pending = self.pending_downloads.write().await;
        pending.push(stat);

        if pending.len() >= 100 {
            self.flush_downloads().await?;
        }

        Ok(())
    }

    pub async fn record_search(&self, stat: SearchStat) -> Result<()> {
        if !self.config.enabled || !self.config.track_searches {
            return Ok(());
        }

        let mut pending = self.pending_searches.write().await;
        pending.push(stat);

        if pending.len() >= 100 {
            self.flush_searches().await?;
        }

        Ok(())
    }

    async fn flush_downloads(&self) -> Result<()> {
        let mut pending = self.pending_downloads.write().await;
        if pending.is_empty() {
            return Ok(());
        }

        let stats = std::mem::take(&mut *pending);
        
        let mut tx = self.db.pool().begin().await?;
        
        for stat in stats {
            sqlx::query(
                r#"
                INSERT INTO download_stats (package_name, package_version, architecture, component, client_ip, user_agent, bytes_sent, timestamp)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(&stat.package_name)
            .bind(&stat.package_version)
            .bind(&stat.architecture)
            .bind(&stat.component)
            .bind(&stat.client_ip)
            .bind(&stat.user_agent)
            .bind(stat.bytes_sent as i64)
            .bind(stat.timestamp)
            .execute(&mut *tx)
            .await?;
        }
        
        tx.commit().await?;
        
        Ok(())
    }

    async fn flush_searches(&self) -> Result<()> {
        let mut pending = self.pending_searches.write().await;
        if pending.is_empty() {
            return Ok(());
        }

        let stats = std::mem::take(&mut *pending);
        
        let mut tx = self.db.pool().begin().await?;
        
        for stat in stats {
            sqlx::query(
                r#"
                INSERT INTO search_stats (query, client_ip, results_count, timestamp)
                VALUES (?, ?, ?, ?)
                "#,
            )
            .bind(&stat.query)
            .bind(&stat.client_ip)
            .bind(stat.results_count as i64)
            .bind(stat.timestamp)
            .execute(&mut *tx)
            .await?;
        }
        
        tx.commit().await?;
        
        Ok(())
    }

    pub async fn get_stats(&self, days: u32) -> Result<RepositoryStats> {
        let since = Utc::now() - Duration::days(days as i64);
        
        let total_packages: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM packages").fetch_one(self.db.pool()).await.unwrap_or(0);
        
        let total_downloads: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM download_stats WHERE timestamp >= ?"
        )
        .bind(since)
        .fetch_one(self.db.pool())
        .await?;

        let total_searches: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM search_stats WHERE timestamp >= ?"
        )
        .bind(since)
        .fetch_one(self.db.pool())
        .await?;

        let unique_visitors: i64 = sqlx::query_scalar(
            "SELECT COUNT(DISTINCT client_ip) FROM download_stats WHERE timestamp >= ?"
        )
        .bind(since)
        .fetch_one(self.db.pool())
        .await?;

        let popular_packages = self.get_popular_packages(since, 20).await?;
        
        let downloads_by_arch = self.get_downloads_by_arch(since).await?;
        let downloads_by_component = self.get_downloads_by_component(since).await?;
        
        let bandwidth_used: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(bytes_sent), 0) FROM download_stats WHERE timestamp >= ?"
        )
        .bind(since)
        .fetch_one(self.db.pool())
        .await?;

        Ok(RepositoryStats {
            total_packages: total_packages as u64,
            total_downloads: total_downloads as u64,
            total_searches: total_searches as u64,
            unique_visitors: unique_visitors as u64,
            popular_packages,
            downloads_by_arch,
            downloads_by_component,
            bandwidth_used: bandwidth_used as u64,
            period_start: since,
            period_end: Utc::now(),
        })
    }

    pub async fn get_popular_packages(&self, since: DateTime<Utc>, limit: usize) -> Result<Vec<PackagePopularity>> {
        let rows = sqlx::query(
            r#"
            SELECT 
                package_name,
                COUNT(*) as download_count,
                COUNT(DISTINCT client_ip) as unique_ips,
                MAX(timestamp) as last_downloaded
            FROM download_stats
            WHERE timestamp >= ?
            GROUP BY package_name
            ORDER BY download_count DESC
            LIMIT ?
            "#,
        )
        .bind(since)
        .bind(limit as i64)
        .fetch_all(self.db.pool())
        .await?;

        let mut packages = Vec::new();
        for row in rows {
            packages.push(PackagePopularity {
                package_name: row.get("package_name"),
                download_count: row.get::<i64, _>("download_count") as u64,
                unique_ips: row.get::<i64, _>("unique_ips") as u64,
                last_downloaded: row.get("last_downloaded"),
            });
        }

        Ok(packages)
    }

    async fn get_downloads_by_arch(&self, since: DateTime<Utc>) -> Result<HashMap<String, u64>> {
        let rows = sqlx::query(
            "SELECT architecture, COUNT(*) as count FROM download_stats WHERE timestamp >= ? GROUP BY architecture"
        )
        .bind(since)
        .fetch_all(self.db.pool())
        .await?;

        let mut map = HashMap::new();
        for row in rows {
            map.insert(row.get("architecture"), row.get::<i64, _>("count") as u64);
        }

        Ok(map)
    }

    async fn get_downloads_by_component(&self, since: DateTime<Utc>) -> Result<HashMap<String, u64>> {
        let rows = sqlx::query(
            "SELECT component, COUNT(*) as count FROM download_stats WHERE timestamp >= ? GROUP BY component"
        )
        .bind(since)
        .fetch_all(self.db.pool())
        .await?;

        let mut map = HashMap::new();
        for row in rows {
            map.insert(row.get("component"), row.get::<i64, _>("count") as u64);
        }

        Ok(map)
    }

    pub async fn start_aggregation_task(&self) {
        if !self.config.enabled {
            return;
        }

        let mut interval = interval(TokioDuration::from_secs(self.config.aggregation_interval));
        let db = self.db.clone();
        let retention_days = self.config.retention_days;

        tokio::spawn(async move {
            loop {
                interval.tick().await;
                
                let cutoff = Utc::now() - Duration::days(retention_days as i64);
                
                if let Err(e) = sqlx::query("DELETE FROM download_stats WHERE timestamp < ?")
                    .bind(cutoff)
                    .execute(db.pool())
                    .await
                {
                    tracing::error!("Failed to clean old download stats: {}", e);
                }
                
                if let Err(e) = sqlx::query("DELETE FROM search_stats WHERE timestamp < ?")
                    .bind(cutoff)
                    .execute(db.pool())
                    .await
                {
                    tracing::error!("Failed to clean old search stats: {}", e);
                }
                
                info!("Cleaned up stats older than {} days", retention_days);
            }
        });
    }

    pub async fn flush(&self) -> Result<()> {
        self.flush_downloads().await?;
        self.flush_searches().await?;
        Ok(())
    }
}