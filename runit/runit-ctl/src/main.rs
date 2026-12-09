//! runit-ctl - Control interface for runit

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use clap::Parser;
use runit_core::{Error, Result, ServiceState};
use runit_core::ipc::ControlClient;
use axum::{Router, Json, extract::{State, Path, Query}, http::StatusCode, response::IntoResponse};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use tracing::{error, info, Level};
use tracing_subscriber::FmtSubscriber;

#[derive(Parser)]
#[command(name = "runit-ctl", version, about = "Control interface for runit")]
struct Cli {
    /// Control socket
    #[arg(short, long, default_value = "/run/runit/control")]
    socket: PathBuf,

    /// HTTP listen address
    #[arg(long, default_value = "127.0.0.1:8080")]
    http_addr: SocketAddr,

    /// Service directory
    #[arg(short, long, default_value = "/etc/runit/sv")]
    service_dir: PathBuf,

    /// Log level
    #[arg(short, long, default_value = "info")]
    log_level: Level,
}

#[derive(Deserialize)]
struct ServiceAction {
    force: Option<bool>,
}

#[derive(Serialize)]
struct ApiResponse<T> {
    success: bool,
    data: Option<T>,
    error: Option<String>,
}

impl<T> ApiResponse<T> {
    fn ok(data: T) -> Self {
        Self { success: true, data: Some(data), error: None }
    }
    fn err(msg: String) -> Self {
        Self { success: false, data: None, error: Some(msg) }
    }
}

#[derive(Serialize)]
struct ServiceListItem {
    name: String,
    state: String,
    pid: Option<u32>,
    enabled: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let subscriber = FmtSubscriber::builder()
        .with_max_level(cli.log_level)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    // Create shared state
    let state = Arc::new(AppState {
        socket: cli.socket.clone(),
        service_dir: cli.service_dir.clone(),
        client: RwLock::new(ControlClient::new(&cli.socket)),
    });

    // Build router
    let app = Router::new()
        .route("/services", get(list_services))
        .route("/services/:name", get(get_service))
        .route("/services/:name/start", post(start_service))
        .route("/services/:name/stop", post(stop_service))
        .route("/services/:name/restart", post(restart_service))
        .route("/services/:name/enable", post(enable_service))
        .route("/services/:name/disable", post(disable_service))
        .route("/services/:name/reload", post(reload_service))
        .route("/services/:name/status", get(get_service_status))
        .route("/services/:name/logs", get(get_service_logs))
        .route("/metrics", get(get_metrics))
        .route("/health", get(health_check))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(cli.http_addr).await?;
    info!("runit-ctl HTTP server listening on {}", cli.http_addr);

    axum::serve(listener, app).await?;
    Ok(())
}

struct AppState {
    socket: PathBuf,
    service_dir: PathBuf,
    client: RwLock<ControlClient>,
}

async fn list_services(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let mut client = state.client.write().await;
    match client.list().await {
        Ok(services) => {
            let items: Vec<_> = services.into_iter()
                .map(|name| ServiceListItem {
                    name: name.clone(),
                    state: "unknown".to_string(), // Would get actual state
                    pid: None,
                    enabled: false,
                })
                .collect();
            Json(ApiResponse::ok(items)).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<Vec<ServiceListItem>>::err(e.to_string())),
        ).into_response(),
    }
}

async fn get_service(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    let mut client = state.client.write().await;
    match client.status(&name).await {
        Ok(status) => Json(ApiResponse::ok(status)).into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(ApiResponse::<runit_core::ServiceStatus>::err(e.to_string())),
        ).into_response(),
    }
}

async fn start_service(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    let mut client = state.client.write().await;
    match client.start(&name).await {
        Ok(resp) => Json(ApiResponse::ok(resp)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<runit_core::ipc::ControlResponse>::err(e.to_string())),
        ).into_response(),
    }
}

async fn stop_service(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Query(params): Query<ServiceAction>,
) -> impl IntoResponse {
    let mut client = state.client.write().await;
    match client.stop(&name, params.force.unwrap_or(false)).await {
        Ok(resp) => Json(ApiResponse::ok(resp)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<runit_core::ipc::ControlResponse>::err(e.to_string())),
        ).into_response(),
    }
}

async fn restart_service(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    let mut client = state.client.write().await;
    match client.restart(&name).await {
        Ok(resp) => Json(ApiResponse::ok(resp)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<runit_core::ipc::ControlResponse>::err(e.to_string())),
        ).into_response(),
    }
}

async fn enable_service(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    let mut client = state.client.write().await;
    match client.enable(&name).await {
        Ok(resp) => Json(ApiResponse::ok(resp)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<runit_core::ipc::ControlResponse>::err(e.to_string())),
        ).into_response(),
    }
}

async fn disable_service(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    let mut client = state.client.write().await;
    match client.disable(&name).await {
        Ok(resp) => Json(ApiResponse::ok(resp)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<runit_core::ipc::ControlResponse>::err(e.to_string())),
        ).into_response(),
    }
}

async fn reload_service(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    let mut client = state.client.write().await;
    match client.reload(&name).await {
        Ok(resp) => Json(ApiResponse::ok(resp)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<runit_core::ipc::ControlResponse>::err(e.to_string())),
        ).into_response(),
    }
}

async fn get_service_status(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    let mut client = state.client.write().await;
    match client.status(&name).await {
        Ok(status) => Json(ApiResponse::ok(status)).into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(ApiResponse::<runit_core::ServiceStatus>::err(e.to_string())),
        ).into_response(),
    }
}

async fn get_service_logs(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> impl IntoResponse {
    let lines = params.get("lines").and_then(|v| v.parse().ok()).unwrap_or(100);
    let follow = params.get("follow").map(|v| v == "true").unwrap_or(false);
    
    // Would tail logs from log directory
    let log_path = state.service_dir.join(&name).join("log").join("current");
    
    if !log_path.exists() {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiResponse::<String>::err("Log file not found".to_string())),
        ).into_response();
    }

    // Simple implementation - read last N lines
    let content = tokio::fs::read_to_string(&log_path).await.unwrap_or_default();
    let lines_vec: Vec<&str> = content.lines().rev().take(lines).collect();
    let output = lines_vec.into_iter().rev().collect::<Vec<_>>().join("\n");
    
    Json(ApiResponse::ok(output)).into_response()
}

async fn get_metrics() -> impl IntoResponse {
    // Would return Prometheus metrics
    Json(ApiResponse::ok("Metrics endpoint - integrate with Prometheus exporter")).into_response()
}

async fn health_check() -> impl IntoResponse {
    Json(ApiResponse::ok("OK")).into_response()
}