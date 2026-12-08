//! Registry API handlers

use axum::{
    extract::{Path, Query, State, Multipart},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::{RegistryServer, storage::Storage};

/// API state
pub struct ApiState {
    pub server: RegistryServer,
}

/// Manifest API
pub struct ManifestApi;

impl ManifestApi {
    /// GET /v2/<name>/manifests/<reference>
    pub async fn get_manifest(
        State(state): State<ApiState>,
        Path((name, reference)): Path<(String, String)>,
        headers: HeaderMap,
    ) -> Result<Response, RegistryError> {
        let accept = headers.get(header::ACCEPT)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("application/vnd.oci.image.manifest.v1+json");

        let (data, media_type) = state.server.storage.get_manifest(&name, &reference).await?
            .ok_or(RegistryError::NotFound)?;

        // Check accept header matches
        if !media_type_matches(accept, &media_type) {
            return Err(RegistryError::ManifestInvalid);
        }

        let mut response = Response::new(axum::body::Body::from(data));
        response.headers_mut().insert(header::CONTENT_TYPE, media_type.parse().unwrap());
        response.headers_mut().insert(header::ETAG, format!("\"{}\"", reference).parse().unwrap());
        response.headers_mut().insert("Docker-Content-Digest", reference.parse().unwrap());
        
        Ok(response)
    }

    /// HEAD /v2/<name>/manifests/<reference>
    pub async fn head_manifest(
        State(state): State<ApiState>,
        Path((name, reference)): Path<(String, String)>,
    ) -> Result<Response, RegistryError> {
        let exists = state.server.storage.get_manifest(&name, &reference).await?.is_some();
        if !exists {
            return Err(RegistryError::NotFound);
        }

        Ok(StatusCode::OK.into_response())
    }

    /// PUT /v2/<name>/manifests/<reference>
    pub async fn put_manifest(
        State(state): State<ApiState>,
        Path((name, reference)): Path<(String, String)>,
        headers: HeaderMap,
        body: axum::body::Bytes,
    ) -> Result<Response, RegistryError> {
        let content_type = headers.get(header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("application/vnd.oci.image.manifest.v1+json");

        // Validate manifest
        validate_manifest(&body, content_type)?;

        state.server.storage.put_manifest(&name, &reference, &body, content_type).await?;

        Ok(StatusCode::CREATED.into_response())
    }

    /// DELETE /v2/<name>/manifests/<reference>
    pub async fn delete_manifest(
        State(state): State<ApiState>,
        Path((name, reference)): Path<(String, String)>,
    ) -> Result<Response, RegistryError> {
        if !state.server.config.api.enable_delete {
            return Err(RegistryError::Unsupported);
        }

        state.server.storage.delete_manifest(&name, &reference).await?;

        Ok(StatusCode::ACCEPTED.into_response())
    }
}

/// Blob API
pub struct BlobApi;

impl BlobApi {
    /// GET /v2/<name>/blobs/<digest>
    pub async fn get_blob(
        State(state): State<ApiState>,
        Path((name, digest)): Path<(String, String)>,
    ) -> Result<Response, RegistryError> {
        let data = state.server.storage.get_blob(&digest).await?
            .ok_or(RegistryError::BlobNotFound)?;

        let mut response = Response::new(axum::body::Body::from(data));
        response.headers_mut().insert(header::CONTENT_TYPE, "application/octet-stream".parse().unwrap());
        response.headers_mut().insert("Docker-Content-Digest", digest.parse().unwrap());
        
        Ok(response)
    }

    /// HEAD /v2/<name>/blobs/<digest>
    pub async fn head_blob(
        State(state): State<ApiState>,
        Path((name, digest)): Path<(String, String)>,
    ) -> Result<Response, RegistryError> {
        let exists = state.server.storage.has_blob(&digest).await?;
        if !exists {
            return Err(RegistryError::BlobNotFound);
        }

        Ok(StatusCode::OK.into_response())
    }

    /// POST /v2/<name>/blobs/uploads/ - Start upload
    pub async fn start_upload(
        State(state): State<ApiState>,
        Path(name): Path<String>,
    ) -> Result<Response, RegistryError> {
        let uuid = state.server.storage.begin_upload().await?;
        
        let mut response = StatusCode::ACCEPTED.into_response();
        response.headers_mut().insert("Location", format!("/v2/{}/blobs/uploads/{}", name, uuid).parse().unwrap());
        response.headers_mut().insert("Range", "0-0".parse().unwrap());
        response.headers_mut().insert("Docker-Upload-UUID", uuid.parse().unwrap());
        
        Ok(response)
    }

    /// PATCH /v2/<name>/blobs/uploads/<uuid> - Upload chunk
    pub async fn upload_chunk(
        State(state): State<ApiState>,
        Path((name, uuid)): Path<(String, String)>,
        headers: HeaderMap,
        body: axum::body::Bytes,
    ) -> Result<Response, RegistryError> {
        let content_range = headers.get("Content-Range")
            .and_then(|h| h.to_str().ok())
            .ok_or(RegistryError::InvalidRange)?;

        let (start, _end) = parse_content_range(content_range)?;
        
        state.server.storage.upload_chunk(&uuid, start, &body).await?;

        let mut response = StatusCode::NO_CONTENT.into_response();
        response.headers_mut().insert("Range", format!("0-{}", start + body.len() as u64 - 1).parse().unwrap());
        response.headers_mut().insert("Docker-Upload-UUID", uuid.parse().unwrap());
        
        Ok(response)
    }

    /// PUT /v2/<name>/blobs/uploads/<uuid>?digest=<digest> - Complete upload
    pub async fn complete_upload(
        State(state): State<ApiState>,
        Path((name, uuid)): Path<(String, String)>,
        Query(params): Query<HashMap<String, String>>,
    ) -> Result<Response, RegistryError> {
        let digest = params.get("digest").ok_or(RegistryError::DigestRequired)?;
        
        state.server.storage.complete_upload(&uuid, digest).await?;

        let mut response = StatusCode::CREATED.into_response();
        response.headers_mut().insert("Location", format!("/v2/{}/blobs/{}", name, digest).parse().unwrap());
        response.headers_mut().insert("Docker-Content-Digest", digest.parse().unwrap());
        
        Ok(response)
    }

    /// DELETE /v2/<name>/blobs/uploads/<uuid> - Cancel upload
    pub async fn cancel_upload(
        State(state): State<ApiState>,
        Path((name, uuid)): Path<(String, String)>,
    ) -> Result<Response, RegistryError> {
        state.server.storage.cancel_upload(&uuid).await?;
        Ok(StatusCode::NO_CONTENT.into_response())
    }

    /// POST /v2/<name>/blobs/mount - Cross-repository mount
    pub async fn mount_blob(
        State(state): State<ApiState>,
        Path(name): Path<String>,
        Json(payload): Json<MountRequest>,
    ) -> Result<Response, RegistryError> {
        let exists = state.server.storage.has_blob(&payload.digest).await?;
        if !exists {
            return Err(RegistryError::BlobNotFound);
        }

        // Blob exists, return success
        Ok(StatusCode::CREATED.into_response())
    }
}

/// Tag API
pub struct TagApi;

impl TagApi {
    /// GET /v2/<name>/tags/list
    pub async fn list_tags(
        State(state): State<ApiState>,
        Path(name): Path<String>,
        Query(params): Query<HashMap<String, String>>,
    ) -> Result<Json<TagListResponse>, RegistryError> {
        let mut tags = state.server.storage.list_tags(&name).await?;
        
        // Apply pagination
        if let Some(n) = params.get("n").and_then(|s| s.parse::<usize>().ok()) {
            tags.truncate(n);
        }
        
        if let Some(last) = params.get("last") {
            tags.retain(|t| t > last);
        }

        Ok(Json(TagListResponse {
            name,
            tags,
        }))
    }
}

/// Catalog API
pub struct CatalogApi;

impl CatalogApi {
    /// GET /v2/_catalog
    pub async fn list_repositories(
        State(state): State<ApiState>,
        Query(params): Query<HashMap<String, String>>,
    ) -> Result<Json<CatalogResponse>, RegistryError> {
        let mut repos = state.server.storage.list_repositories().await?;
        
        // Apply pagination
        if let Some(n) = params.get("n").and_then(|s| s.parse::<usize>().ok()) {
            repos.truncate(n);
        }
        
        if let Some(last) = params.get("last") {
            repos.retain(|r| r > last);
        }

        Ok(Json(CatalogResponse { repositories: repos }))
    }
}

/// API Responses
#[derive(Serialize)]
pub struct TagListResponse {
    pub name: String,
    pub tags: Vec<String>,
}

#[derive(Serialize)]
pub struct CatalogResponse {
    pub repositories: Vec<String>,
}

#[derive(Deserialize)]
pub struct MountRequest {
    pub digest: String,
    pub from: String,
}

/// Registry errors
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("Not found")]
    NotFound,
    #[error("Blob not found")]
    BlobNotFound,
    #[error("Manifest invalid")]
    ManifestInvalid,
    #[error("Digest required")]
    DigestRequired,
    #[error("Invalid range")]
    InvalidRange,
    #[error("Unsupported operation")]
    Unsupported,
    #[error("Storage error: {0}")]
    Storage(#[from] anyhow::Error),
}

impl IntoResponse for RegistryError {
    fn into_response(self) -> Response {
        let (status, code, message) = match &self {
            RegistryError::NotFound => (StatusCode::NOT_FOUND, "NOT_FOUND", "Not found"),
            RegistryError::BlobNotFound => (StatusCode::NOT_FOUND, "BLOB_NOT_FOUND", "Blob not found"),
            RegistryError::ManifestInvalid => (StatusCode::BAD_REQUEST, "MANIFEST_INVALID", "Manifest invalid"),
            RegistryError::DigestRequired => (StatusCode::BAD_REQUEST, "DIGEST_REQUIRED", "Digest required"),
            RegistryError::InvalidRange => (StatusCode::BAD_REQUEST, "INVALID_RANGE", "Invalid range"),
            RegistryError::Unsupported => (StatusCode::METHOD_NOT_ALLOWED, "UNSUPPORTED", "Unsupported operation"),
            RegistryError::Storage(e) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", &e.to_string()),
        };

        let body = serde_json::json!({
            "errors": [{
                "code": code,
                "message": message,
            }]
        });

        (status, Json(body)).into_response()
    }
}

/// Validate manifest content
fn validate_manifest(data: &[u8], media_type: &str) -> Result<(), RegistryError> {
    // Basic validation - would parse and validate manifest structure
    if data.is_empty() {
        return Err(RegistryError::ManifestInvalid);
    }
    
    // Check it's valid JSON
    serde_json::from_slice::<serde_json::Value>(data)
        .map_err(|_| RegistryError::ManifestInvalid)?;
    
    Ok(())
}

/// Check if media type matches accept header
fn media_type_matches(accept: &str, actual: &str) -> bool {
    // Simplified matching
    accept == "*/*" || accept == actual || accept.contains(&actual.split(';').next().unwrap_or(actual))
}

/// Parse Content-Range header
fn parse_content_range(range: &str) -> Result<(u64, u64), RegistryError> {
    // Format: bytes start-end/total
    let range = range.strip_prefix("bytes ").ok_or(RegistryError::InvalidRange)?;
    let parts: Vec<&str> = range.split('/').collect();
    let start_end: Vec<&str> = parts[0].split('-').collect();
    
    let start = start_end[0].parse().map_err(|_| RegistryError::InvalidRange)?;
    let end = start_end[1].parse().map_err(|_| RegistryError::InvalidRange)?;
    
    Ok((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_content_range() {
        let (start, end) = parse_content_range("bytes 0-1023/2048").unwrap();
        assert_eq!(start, 0);
        assert_eq!(end, 1023);
    }

    #[test]
    fn test_media_type_match() {
        assert!(media_type_matches("*/*", "application/json"));
        assert!(media_type_matches("application/json", "application/json"));
    }
}