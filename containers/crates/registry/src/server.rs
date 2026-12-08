//! Registry HTTP server

use axum::{
    Router,
    routing::{get, head, put, post, patch, delete},
    middleware,
};
use tower_http::{
    cors::{CorsLayer, Any},
    trace::TraceLayer,
    compression::CompressionLayer,
};
use crate::{RegistryServer, ApiState, api::*};

/// Create router
pub async fn create_router(server: &RegistryServer) -> anyhow::Result<Router> {
    let state = ApiState { server: server.clone() };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        // Health check
        .route("/health", get(health_check))
        .route("/v2/", get(api_version))
        
        // Catalog
        .route("/v2/_catalog", get(CatalogApi::list_repositories))
        
        // Manifests
        .route("/v2/{name}/manifests/{reference}", get(ManifestApi::get_manifest))
        .route("/v2/{name}/manifests/{reference}", head(ManifestApi::head_manifest))
        .route("/v2/{name}/manifests/{reference}", put(ManifestApi::put_manifest))
        .route("/v2/{name}/manifests/{reference}", delete(ManifestApi::delete_manifest))
        
        // Blobs
        .route("/v2/{name}/blobs/{digest}", get(BlobApi::get_blob))
        .route("/v2/{name}/blobs/{digest}", head(BlobApi::head_blob))
        .route("/v2/{name}/blobs/uploads/", post(BlobApi::start_upload))
        .route("/v2/{name}/blobs/uploads/{uuid}", patch(BlobApi::upload_chunk))
        .route("/v2/{name}/blobs/uploads/{uuid}", put(BlobApi::complete_upload))
        .route("/v2/{name}/blobs/uploads/{uuid}", delete(BlobApi::cancel_upload))
        .route("/v2/{name}/blobs/mount", post(BlobApi::mount_blob))
        
        // Tags
        .route("/v2/{name}/tags/list", get(TagApi::list_tags))
        
        // Metrics
        .route(&server.config.metrics.path, get(metrics_handler))
        
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(CompressionLayer::new())
        .with_state(state);

    Ok(app)
}

/// Health check endpoint
async fn health_check() -> &'static str {
    "OK"
}

/// API version endpoint
async fn api_version() -> &'static str {
    "Docker-Distribution-API-Version: registry/2.0"
}

/// Metrics endpoint
async fn metrics_handler(State(state): State<ApiState>) -> String {
    // Would return Prometheus metrics
    format!(
        r#"# HELP registry_requests_total Total requests
# TYPE registry_requests_total counter
registry_requests_total{{method="GET",endpoint="/v2/"}} 0
"#
    )
}

/// Run server with TLS
pub async fn run_with_tls(server: &RegistryServer) -> anyhow::Result<()> {
    let app = create_router(server).await?;
    
    let tls = server.config.tls.as_ref()
        .ok_or_else(|| anyhow::anyhow!("TLS not configured"))?;
    
    let config = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(
            vec![rustls::Certificate(std::fs::read(&tls.cert_file)?)],
            rustls::PrivateKey(std::fs::read(&tls.key_file)?),
        )?;

    let addr = format!("{}:{}", server.config.address, server.config.port);
    let listener = tokio_rustls::TcpListener::bind(&addr).await?;
    let tls_listener = tokio_rustls::TlsAcceptor::from(std::sync::Arc::new(config)).accept(listener).await?;

    axum::serve(tls_listener, app).await?;
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_create_router() {
        // Would test router creation
    }
}