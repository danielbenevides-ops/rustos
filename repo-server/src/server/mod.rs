use crate::auth::{auth_middleware, AuthManager};
use crate::cdn::CdnManager;
use crate::config::AppConfig;
use crate::database::Database;
use crate::error::{RepoError, Result};
use crate::gpg::GpgManager;
use crate::health::{HealthChecker, HealthStatus, HealthState};
use crate::mirror::MirrorManager;
use crate::repository::{Repository, Package, SearchResult, VersionComparison, VersionOrdering};
use crate::stats::{StatsManager, DownloadStat, SearchStat, RepositoryStats};
use axum::{
    body::Body,
    extract::{Path, Query, State, Multipart},
    http::{HeaderMap, HeaderValue, StatusCode, Method},
    middleware,
    response::{IntoResponse, Json, Response},
    routing::{get, post, put, delete},
    Router,
};
use governor::{Quota, RateLimiter, clock::QuantaClock, state::InMemoryState, middleware::NoOpMiddleware};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tempfile;
use tokio::fs;
use tokio::sync::RwLock;
use tokio_util::io::ReaderStream;
use tower::ServiceBuilder;
use tower_http::{
    cors::{Any, CorsLayer},
    compression::CompressionLayer,
    limit::RequestBodyLimitLayer,
    trace::TraceLayer,
    services::ServeDir,
};
use tracing::{info, warn, error};

type GovRateLimiter = RateLimiter<governor::state::NotKeyed, InMemoryState, QuantaClock, NoOpMiddleware>;

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: Arc<Database>,
    pub repository: Arc<Repository>,
    pub gpg_manager: Arc<GpgManager>,
    pub mirror_manager: Arc<MirrorManager>,
    pub cdn_manager: Arc<CdnManager>,
    pub auth_manager: Arc<AuthManager>,
    pub health_checker: Arc<HealthChecker>,
    pub stats_manager: Arc<StatsManager>,
    pub rate_limiter: Arc<GovRateLimiter>,
}

pub async fn create_app(config: AppConfig) -> Result<Router> {
    let db = Database::new(&config.database).await?;
    
    let repository = Arc::new(Repository::new(
        config.repository.root_path.clone(),
        config.repository.index_path.clone(),
        config.repository.architectures.clone(),
        config.repository.components.clone(),
    ));
    repository.init().await?;

    let gpg_manager = Arc::new(GpgManager::new(
        config.gpg.keyring_path.clone(),
        if config.gpg.signing_key.is_empty() { None } else { Some(config.gpg.signing_key.clone()) },
        if config.gpg.signing_passphrase.is_empty() { None } else { Some(config.gpg.signing_passphrase.clone()) },
    ));
    gpg_manager.init().await?;

    let mirror_manager = Arc::new(MirrorManager::new(config.mirror.clone(), repository.clone()));
    
    let cdn_manager = Arc::new(CdnManager::new(config.cdn.clone()));
    
    let auth_manager = Arc::new(AuthManager::new(config.auth.clone()));
    
    let stats_manager = Arc::new(StatsManager::new(config.stats.clone(), db.clone()));
    stats_manager.init().await?;

    let health_checker = Arc::new(HealthChecker::new(
        config.health.clone(),
        db.clone(),
        repository.clone(),
        gpg_manager.clone(),
        mirror_manager.clone(),
        stats_manager.clone(),
    ));

    let quota = Quota::per_minute(std::num::NonZeroU32::new(config.rate_limit.requests_per_minute).unwrap())
        .allow_burst(std::num::NonZeroU32::new(config.rate_limit.burst).unwrap());
    let rate_limiter = Arc::new(GovRateLimiter::direct(quota));

    let state = AppState {
        config: config.clone(),
        db,
        repository,
        gpg_manager,
        mirror_manager,
        cdn_manager,
        auth_manager,
        health_checker,
        stats_manager,
        rate_limiter,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::HEAD])
        .allow_headers(Any);

    let app = Router::new()
        .route(&config.health.path, get(health_check))
        .route("/api/v1/packages", get(list_packages))
        .route("/api/v1/packages/:name", get(get_package))
        .route("/api/v1/packages/:name/:version", get(get_package_version))
        .route("/api/v1/packages", post(upload_package))
        .route("/api/v1/packages/:name/:version", delete(delete_package))
        .route("/api/v1/search", get(search_packages))
        .route("/api/v1/compare", get(compare_versions))
        .route("/api/v1/download/:arch/:component/:filename", get(download_package))
        .route("/api/v1/repodata/:arch/:component/sig", get(get_repodata_sig))
        .route("/api/v1/repodata/:arch/:component", get(get_repodata))
        .route("/api/v1/gpg/keys", get(list_gpg_keys))
        .route("/api/v1/gpg/keys", post(import_gpg_key))
        .route("/api/v1/gpg/keys/:fingerprint", get(get_gpg_key))
        .route("/api/v1/gpg/keys/:fingerprint", delete(delete_gpg_key))
        .route("/api/v1/gpg/keys/:fingerprint/export", get(export_gpg_key))
        .route("/api/v1/gpg/generate", post(generate_gpg_key))
        .route("/api/v1/mirror/sync", post(trigger_mirror_sync))
        .route("/api/v1/mirror/status", get(mirror_status))
        .route("/api/v1/cdn/purge", post(purge_cdn))
        .route("/api/v1/stats", get(get_stats))
        .route("/api/v1/stats/popular", get(get_popular_packages))
        .nest_service("/packages", ServeDir::new(&config.repository.root_path))
        .nest_service("/repodata", ServeDir::new(&config.repository.index_path))
        .layer(
            ServiceBuilder::new()
                .layer(TraceLayer::new_for_http())
                .layer(CompressionLayer::new())
                .layer(RequestBodyLimitLayer::new(config.server.max_body_size))
                .layer(cors)
        )
        .with_state(state);

    Ok(app)
}

async fn health_check(State(state): State<AppState>) -> Result<Json<HealthStatus>> {
    let status = state.health_checker.check().await?;
    Ok(Json(status))
}

async fn list_packages(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<Package>>> {
    let arch = params.get("arch").map(|s| s.as_str()).unwrap_or("x86_64");
    let component = params.get("component").map(|s| s.as_str()).unwrap_or("base");
    
    let index = state.repository.load_index(arch, component).await?;
    let mut packages = Vec::new();
    
    for pkgs in index.packages.values() {
        packages.extend(pkgs.clone());
    }
    
    Ok(Json(packages))
}

async fn get_package(
    State(state): State<AppState>,
    Path(name): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Package>> {
    let arch = params.get("arch").map(|s| s.as_str()).unwrap_or("x86_64");
    let component = params.get("component").map(|s| s.as_str()).unwrap_or("base");
    
    let package = state.repository.get_package(&name, None, arch, component).await?;
    Ok(Json(package))
}

async fn get_package_version(
    State(state): State<AppState>,
    Path((name, version)): Path<(String, String)>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Package>> {
    let arch = params.get("arch").map(|s| s.as_str()).unwrap_or("x86_64");
    let component = params.get("component").map(|s| s.as_str()).unwrap_or("base");
    
    let package = state.repository.get_package(&name, Some(&version), arch, component).await?;
    Ok(Json(package))
}

async fn upload_package(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<Package>> {
    if state.config.auth.enabled {
        let auth_header = headers.get("Authorization").and_then(|h| h.to_str().ok());
        if auth_header.is_none() {
            return Err(RepoError::Auth("Missing authorization header".to_string()));
        }
        state.auth_manager.verify_token(auth_header.unwrap()).await?;
    }

    let mut package_data = Vec::new();
    let mut arch = "x86_64".to_string();
    let mut component = "base".to_string();

    while let Some(field) = multipart.next_field().await? {
        let name = field.name().unwrap_or("").to_string();
        
        match name.as_str() {
            "package" => {
                package_data = field.bytes().await?.to_vec();
            }
            "arch" => {
                arch = field.text().await?;
            }
            "component" => {
                component = field.text().await?;
            }
            _ => {}
        }
    }

    if package_data.is_empty() {
        return Err(RepoError::InvalidRequest("No package data provided".to_string()));
    }

    let temp_path = tempfile::NamedTempFile::new()?;
    tokio::fs::write(temp_path.path(), &package_data).await?;

    let package = state.repository.add_package(temp_path.path(), &arch, &component).await?;

    if state.config.cdn.enabled && state.config.cdn.purge_on_update {
        let urls = vec![format!("https://{}/packages/{}/{}/{}", 
            "mirror.rustos.org", arch, component, 
            format!("{}-{}-{}.xbps", package.name, package.version, arch))];
        state.cdn_manager.purge_cache(urls).await.ok();
    }

    let client_ip = headers.get("X-Forwarded-For")
        .or_else(|| headers.get("X-Real-IP"))
        .and_then(|h| h.to_str().ok())
        .unwrap_or("unknown")
        .to_string();

    state.stats_manager.record_download(DownloadStat {
        id: 0,
        package_name: package.name.clone(),
        package_version: package.version.clone(),
        architecture: arch,
        component: component.clone(),
        client_ip,
        user_agent: headers.get("User-Agent").and_then(|h| h.to_str().ok()).map(String::from),
        bytes_sent: package_data.len() as u64,
        timestamp: chrono::Utc::now(),
    }).await?;

    Ok(Json(package))
}

async fn delete_package(
    State(state): State<AppState>,
    Path((name, version)): Path<(String, String)>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<StatusCode> {
    if state.config.auth.enabled {
        let auth_header = headers.get("Authorization").and_then(|h| h.to_str().ok());
        if auth_header.is_none() {
            return Err(RepoError::Auth("Missing authorization header".to_string()));
        }
        state.auth_manager.verify_token(auth_header.unwrap()).await?;
    }

    let arch = params.get("arch").map(|s| s.as_str()).unwrap_or("x86_64");
    let component = params.get("component").map(|s| s.as_str()).unwrap_or("base");

    state.repository.remove_package(&name, &version, arch, component).await?;
    
    if state.config.cdn.enabled && state.config.cdn.purge_on_update {
        let urls = vec![format!("https://{}/packages/{}/{}/{}", 
            "mirror.rustos.org", arch, component, 
            format!("{}-{}-{}.xbps", name, version, arch))];
        state.cdn_manager.purge_cache(urls).await.ok();
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn search_packages(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<SearchResult>> {
    let query = params.get("q").cloned().unwrap_or_default();
    let arch = params.get("arch").map(|s| s.as_str());
    let component = params.get("component").map(|s| s.as_str());
    let page = params.get("page").and_then(|s| s.parse().ok()).unwrap_or(0);
    let per_page = params.get("per_page").and_then(|s| s.parse().ok()).unwrap_or(20).min(100);

    let result = state.repository.search(&query, arch, component, page, per_page).await?;

    let client_ip = "unknown".to_string();
    state.stats_manager.record_search(SearchStat {
        id: 0,
        query: query.clone(),
        client_ip,
        results_count: result.packages.len(),
        timestamp: chrono::Utc::now(),
    }).await?;

    Ok(Json(result))
}

async fn compare_versions(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<VersionComparison>> {
    let name = params.get("name").ok_or_else(|| RepoError::InvalidRequest("Missing name parameter".to_string()))?;
    let version1 = params.get("v1").ok_or_else(|| RepoError::InvalidRequest("Missing v1 parameter".to_string()))?;
    let version2 = params.get("v2").ok_or_else(|| RepoError::InvalidRequest("Missing v2 parameter".to_string()))?;
    let arch = params.get("arch").map(|s| s.as_str()).unwrap_or("x86_64");
    let component = params.get("component").map(|s| s.as_str()).unwrap_or("base");

    let comparison = state.repository.compare_versions(name, version1, version2, arch, component).await?;
    Ok(Json(comparison))
}

async fn download_package(
    State(state): State<AppState>,
    Path((arch, component, filename)): Path<(String, String, String)>,
    headers: HeaderMap,
) -> Result<Response> {
    let file_path = state.repository.root_path.join(&arch).join(&component).join(&filename);
    
    if !file_path.exists() {
        return Err(RepoError::PackageNotFound(filename));
    }

    let file = tokio::fs::File::open(&file_path).await?;
    let metadata = file.metadata().await?;
    let size = metadata.len();

    let client_ip = headers.get("X-Forwarded-For")
        .or_else(|| headers.get("X-Real-IP"))
        .and_then(|h| h.to_str().ok())
        .unwrap_or("unknown")
        .to_string();

    let package_name = filename.split('-').next().unwrap_or("unknown").to_string();
    let package_version = filename.split('-').nth(1).unwrap_or("unknown").to_string();

    state.stats_manager.record_download(DownloadStat {
        id: 0,
        package_name,
        package_version,
        architecture: arch.clone(),
        component: component.clone(),
        client_ip,
        user_agent: headers.get("User-Agent").and_then(|h| h.to_str().ok()).map(String::from),
        bytes_sent: size,
        timestamp: chrono::Utc::now(),
    }).await?;

    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);

    let mut response = Response::new(body);
    response.headers_mut().insert(
        "Content-Type",
        HeaderValue::from_static("application/x-xbps"),
    );
    response.headers_mut().insert(
        "Content-Length",
        HeaderValue::from_str(&size.to_string()).unwrap(),
    );
    response.headers_mut().insert(
        "Content-Disposition",
        HeaderValue::from_str(&format!("attachment; filename=\"{}\"", filename)).unwrap(),
    );

    Ok(response)
}

async fn get_repodata(
    State(state): State<AppState>,
    Path((arch, component)): Path<(String, String)>,
) -> Result<Response> {
    let index_file = state.repository.index_path.join(&arch).join(&component).join("repodata.json.zst");
    
    if !index_file.exists() {
        return Err(RepoError::NotFound(format!("Repodata not found for {}/{}", arch, component)));
    }

    let data = tokio::fs::read(&index_file).await?;
    
    let mut response = Response::new(Body::from(data));
    response.headers_mut().insert(
        "Content-Type",
        HeaderValue::from_static("application/json+zstd"),
    );
    response.headers_mut().insert(
        "Content-Encoding",
        HeaderValue::from_static("zstd"),
    );

    Ok(response)
}

async fn get_repodata_sig(
    State(state): State<AppState>,
    Path((arch, component)): Path<(String, String)>,
) -> Result<Response> {
    let sig_file = state.repository.index_path.join(&arch).join(&component).join("repodata.json.zst.sig");
    
    if !sig_file.exists() {
        if state.config.repository.sign_repodata {
            let index_file = state.repository.index_path.join(&arch).join(&component).join("repodata.json.zst");
            let data = tokio::fs::read(&index_file).await?;
            let signature = state.gpg_manager.sign_data(&data).await?;
            tokio::fs::write(&sig_file, &signature).await?;
        } else {
            return Err(RepoError::NotFound("Signature not found and signing is disabled".to_string()));
        }
    }

    let data = tokio::fs::read(&sig_file).await?;
    
    let mut response = Response::new(Body::from(data));
    response.headers_mut().insert(
        "Content-Type",
        HeaderValue::from_static("application/pgp-signature"),
    );

    Ok(response)
}

async fn list_gpg_keys(State(state): State<AppState>) -> Result<Json<Vec<crate::gpg::KeyInfo>>> {
    let keys = state.gpg_manager.list_keys().await?;
    Ok(Json(keys))
}

async fn import_gpg_key(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<serde_json::Value>> {
    if state.config.auth.enabled {
        let auth_header = headers.get("Authorization").and_then(|h| h.to_str().ok());
        if auth_header.is_none() {
            return Err(RepoError::Auth("Missing authorization header".to_string()));
        }
        state.auth_manager.verify_token(auth_header.unwrap()).await?;
    }

    let fingerprint = state.gpg_manager.import_key(&body).await?;
    Ok(Json(serde_json::json!({"fingerprint": fingerprint})))
}

async fn get_gpg_key(
    State(state): State<AppState>,
    Path(fingerprint): Path<String>,
) -> Result<Json<crate::gpg::KeyInfo>> {
    let key = state.gpg_manager.get_key(&fingerprint).await?
        .ok_or_else(|| RepoError::NotFound(format!("Key not found: {}", fingerprint)))?;
    
    let keys = state.gpg_manager.list_keys().await?;
    let key_info = keys.into_iter().find(|k| k.fingerprint == fingerprint)
        .ok_or_else(|| RepoError::NotFound(format!("Key not found: {}", fingerprint)))?;
    
    Ok(Json(key_info))
}

async fn delete_gpg_key(
    State(state): State<AppState>,
    Path(fingerprint): Path<String>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<StatusCode> {
    if state.config.auth.enabled {
        let auth_header = headers.get("Authorization").and_then(|h| h.to_str().ok());
        if auth_header.is_none() {
            return Err(RepoError::Auth("Missing authorization header".to_string()));
        }
        state.auth_manager.verify_token(auth_header.unwrap()).await?;
    }

    let secret = params.get("secret").map(|s| s == "true").unwrap_or(false);
    state.gpg_manager.delete_key(&fingerprint, secret).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn export_gpg_key(
    State(state): State<AppState>,
    Path(fingerprint): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Response> {
    let secret = params.get("secret").map(|s| s == "true").unwrap_or(false);
    
    let data = if secret {
        let passphrase = params.get("passphrase")
            .ok_or_else(|| RepoError::InvalidRequest("Passphrase required for private key export".to_string()))?;
        state.gpg_manager.export_private_key(&fingerprint, passphrase).await?
    } else {
        state.gpg_manager.export_public_key(&fingerprint).await?
    };

    let mut response = Response::new(Body::from(data));
    response.headers_mut().insert(
        "Content-Type",
        HeaderValue::from_static("application/pgp-keys"),
    );
    response.headers_mut().insert(
        "Content-Disposition",
        HeaderValue::from_str(&format!("attachment; filename=\"{}.{}\"", fingerprint, if secret { "sec" } else { "pub" })).unwrap(),
    );

    Ok(response)
}

async fn generate_gpg_key(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(params): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>> {
    if state.config.auth.enabled {
        let auth_header = headers.get("Authorization").and_then(|h| h.to_str().ok());
        if auth_header.is_none() {
            return Err(RepoError::Auth("Missing authorization header".to_string()));
        }
        state.auth_manager.verify_token(auth_header.unwrap()).await?;
    }

    let name = params.get("name").and_then(|v| v.as_str()).ok_or_else(|| RepoError::InvalidRequest("Missing name".to_string()))?;
    let email = params.get("email").and_then(|v| v.as_str()).ok_or_else(|| RepoError::InvalidRequest("Missing email".to_string()))?;
    let passphrase = params.get("passphrase").and_then(|v| v.as_str()).ok_or_else(|| RepoError::InvalidRequest("Missing passphrase".to_string()))?;

    let fingerprint = state.gpg_manager.generate_key(name, email, passphrase).await?;
    Ok(Json(serde_json::json!({"fingerprint": fingerprint})))
}

async fn trigger_mirror_sync(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>> {
    if state.config.auth.enabled {
        let auth_header = headers.get("Authorization").and_then(|h| h.to_str().ok());
        if auth_header.is_none() {
            return Err(RepoError::Auth("Missing authorization header".to_string()));
        }
        state.auth_manager.verify_token(auth_header.unwrap()).await?;
    }

    state.mirror_manager.trigger_sync().await?;
    Ok(Json(serde_json::json!({"status": "sync triggered"})))
}

async fn mirror_status(State(state): State<AppState>) -> Result<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "enabled": state.config.mirror.enabled,
        "mirrors": state.config.mirror.mirrors,
        "sync_interval": state.config.mirror.sync_interval,
    })))
}

async fn purge_cdn(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(params): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>> {
    if state.config.auth.enabled {
        let auth_header = headers.get("Authorization").and_then(|h| h.to_str().ok());
        if auth_header.is_none() {
            return Err(RepoError::Auth("Missing authorization header".to_string()));
        }
        state.auth_manager.verify_token(auth_header.unwrap()).await?;
    }

    let urls: Vec<String> = params.get("urls").and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str()).map(String::from).collect())
        .unwrap_or_default();

    let tags: Vec<String> = params.get("tags").and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str()).map(String::from).collect())
        .unwrap_or_default();

    let purge_all = params.get("all").and_then(|v| v.as_bool()).unwrap_or(false);

    if purge_all {
        state.cdn_manager.purge_all().await?;
    } else if !tags.is_empty() {
        state.cdn_manager.purge_by_tags(tags).await?;
    } else if !urls.is_empty() {
        state.cdn_manager.purge_cache(urls).await?;
    } else {
        return Err(RepoError::InvalidRequest("No purge target specified".to_string()));
    }

    Ok(Json(serde_json::json!({"status": "purged"})))
}

async fn get_stats(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<RepositoryStats>> {
    let days = params.get("days").and_then(|s| s.parse().ok()).unwrap_or(30);
    let stats = state.stats_manager.get_stats(days).await?;
    Ok(Json(stats))
}

async fn get_popular_packages(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<crate::stats::PackagePopularity>>> {
    let days = params.get("days").and_then(|s| s.parse().ok()).unwrap_or(30);
    let limit = params.get("limit").and_then(|s| s.parse().ok()).unwrap_or(20);
    let since = chrono::Utc::now() - chrono::Duration::days(days as i64);
    let packages = state.stats_manager.get_popular_packages(since, limit).await?;
    Ok(Json(packages))
}

pub async fn run_server(config: AppConfig) -> Result<()> {
    let app = create_app(config.clone()).await?;
    
    let addr = SocketAddr::new(config.server.host.parse()?, config.server.port);
    info!("Starting server on {}", addr);
    
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    
    Ok(())
}