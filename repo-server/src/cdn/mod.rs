use crate::config::CdnConfig;
use crate::error::{RepoError, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub struct CdnManager {
    config: CdnConfig,
    client: Client,
}

impl CdnManager {
    pub fn new(config: CdnConfig) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("Failed to create HTTP client");
        
        Self {
            config,
            client,
        }
    }

    pub async fn purge_cache(&self, urls: Vec<String>) -> Result<()> {
        if !self.config.enabled {
            return Ok(());
        }

        match self.config.provider.as_str() {
            "cloudflare" => self.purge_cloudflare(urls).await,
            _ => Err(RepoError::Cdn(format!("Unsupported CDN provider: {}", self.config.provider))),
        }
    }

    async fn purge_cloudflare(&self, urls: Vec<String>) -> Result<()> {
        let url = format!(
            "https://api.cloudflare.com/client/v4/zones/{}/purge_cache",
            self.config.zone_id
        );

        let request = CloudflarePurgeRequest {
            files: urls,
        };

        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.config.api_token))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(RepoError::Cdn(format!("Cloudflare purge failed: {}", error_text)));
        }

        let result: CloudflareResponse<CloudflarePurgeResponse> = response.json().await?;
        
        if !result.success {
            return Err(RepoError::Cdn(format!("Cloudflare purge failed: {:?}", result.errors)));
        }

        Ok(())
    }

    pub async fn purge_by_tags(&self, tags: Vec<String>) -> Result<()> {
        if !self.config.enabled || self.config.provider != "cloudflare" {
            return Ok(());
        }

        let url = format!(
            "https://api.cloudflare.com/client/v4/zones/{}/purge_cache",
            self.config.zone_id
        );

        let request = CloudflarePurgeByTagsRequest {
            tags,
        };

        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.config.api_token))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(RepoError::Cdn(format!("Cloudflare tag purge failed: {}", error_text)));
        }

        let result: CloudflareResponse<CloudflarePurgeResponse> = response.json().await?;
        
        if !result.success {
            return Err(RepoError::Cdn(format!("Cloudflare tag purge failed: {:?}", result.errors)));
        }

        Ok(())
    }

    pub async fn purge_all(&self) -> Result<()> {
        if !self.config.enabled || self.config.provider != "cloudflare" {
            return Ok(());
        }

        let url = format!(
            "https://api.cloudflare.com/client/v4/zones/{}/purge_cache",
            self.config.zone_id
        );

        let request = CloudflarePurgeAllRequest {
            purge_everything: true,
        };

        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.config.api_token))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(RepoError::Cdn(format!("Cloudflare purge all failed: {}", error_text)));
        }

        let result: CloudflareResponse<CloudflarePurgeResponse> = response.json().await?;
        
        if !result.success {
            return Err(RepoError::Cdn(format!("Cloudflare purge all failed: {:?}", result.errors)));
        }

        Ok(())
    }

    pub async fn get_analytics(&self, since: Option<chrono::DateTime<chrono::Utc>>) -> Result<CloudflareAnalytics> {
        if !self.config.enabled || self.config.provider != "cloudflare" {
            return Err(RepoError::Cdn("Cloudflare not configured".to_string()));
        }

        let mut url = format!(
            "https://api.cloudflare.com/client/v4/zones/{}/analytics/dashboard",
            self.config.zone_id
        );

        if let Some(since) = since {
            url.push_str(&format!("?since={}", since.format("%Y-%m-%d")));
        }

        let response = self.client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.config.api_token))
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(RepoError::Cdn(format!("Cloudflare analytics failed: {}", error_text)));
        }

        let result: CloudflareResponse<CloudflareAnalytics> = response.json().await?;
        
        if !result.success {
            return Err(RepoError::Cdn(format!("Cloudflare analytics failed: {:?}", result.errors)));
        }

        Ok(result.result.unwrap())
    }
}

#[derive(Debug, Serialize)]
struct CloudflarePurgeRequest {
    files: Vec<String>,
}

#[derive(Debug, Serialize)]
struct CloudflarePurgeByTagsRequest {
    tags: Vec<String>,
}

#[derive(Debug, Serialize)]
struct CloudflarePurgeAllRequest {
    purge_everything: bool,
}

#[derive(Debug, Deserialize)]
struct CloudflareResponse<T> {
    success: bool,
    errors: Vec<CloudflareError>,
    messages: Vec<CloudflareMessage>,
    result: Option<T>,
}

#[derive(Debug, Deserialize)]
struct CloudflareError {
    code: u32,
    message: String,
}

#[derive(Debug, Deserialize)]
struct CloudflareMessage {
    code: u32,
    message: String,
}

#[derive(Debug, Deserialize)]
struct CloudflarePurgeResponse {
    id: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CloudflareAnalytics {
    pub totals: CloudflareTotals,
    pub timeseries: Vec<CloudflareTimeseries>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CloudflareTotals {
    pub requests: CloudflareMetric,
    pub bandwidth: CloudflareMetric,
    pub threats: CloudflareMetric,
    pub page_views: CloudflareMetric,
    pub uniques: CloudflareMetric,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CloudflareMetric {
    pub all: u64,
    pub cached: u64,
    pub uncached: u64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CloudflareTimeseries {
    pub until: String,
    pub from: String,
    pub requests: CloudflareMetric,
    pub bandwidth: CloudflareMetric,
    pub threats: CloudflareMetric,
    pub page_views: CloudflareMetric,
    pub uniques: CloudflareMetric,
}