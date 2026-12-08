//! BuildKit gRPC API - control, worker, frontend protocols

pub mod control;
pub mod worker;
pub mod frontend;

use tonic::{transport::Server, Request, Response, Status};
use std::sync::Arc;
use tokio::sync::RwLock;
use anyhow::Result;
use tracing::{info, debug};

// Include generated protobuf
pub mod v1 {
    tonic::include_proto!("buildkit.v1");
}

use v1::control_server::Control as ControlTrait;
use v1::worker_server::Worker as WorkerTrait;
use v1::frontend_server::Frontend as FrontendTrait;

/// gRPC server for BuildKit
pub struct GrpcServer {
    control: control::ControlService,
    worker: worker::WorkerService,
    frontend: frontend::FrontendService,
}

impl GrpcServer {
    pub fn new(
        control: control::ControlService,
        worker: worker::WorkerService,
        frontend: frontend::FrontendService,
    ) -> Self {
        Self { control, worker, frontend }
    }
    
    pub async fn serve(&self, addr: &str) -> Result<()> {
        let addr = addr.parse()?;
        
        info!("Starting BuildKit gRPC server on {}", addr);
        
        Server::builder()
            .add_service(self.control.clone().into_server())
            .add_service(self.worker.clone().into_server())
            .add_service(self.frontend.clone().into_server())
            .serve(addr)
            .await?;
        
        Ok(())
    }
}

// Control service implementation
mod control {
    use super::*;
    use v1::{
        SessionRequest, SessionResponse,
        DiskUsageRequest, DiskUsageResponse,
        ListWorkersRequest, ListWorkersResponse,
        PruneRequest, PruneResponse,
        InfoRequest, InfoResponse,
    };
    
    #[derive(Clone)]
    pub struct ControlService {
        sessions: Arc<RwLock<std::collections::HashMap<String, SessionInfo>>>,
    }
    
    #[derive(Debug, Clone)]
    struct SessionInfo {
        id: String,
        created_at: chrono::DateTime<chrono::Utc>,
    }
    
    impl ControlService {
        pub fn new() -> Self {
            Self {
                sessions: Arc::new(RwLock::new(std::collections::HashMap::new())),
            }
        }
    }
    
    #[tonic::async_trait]
    impl ControlTrait for ControlService {
        async fn session(&self, request: Request<SessionRequest>) -> Result<Response<SessionResponse>, Status> {
            let req = request.into_inner();
            let session_id = uuid::Uuid::new_v4().to_string();
            
            self.sessions.write().await.insert(session_id.clone(), SessionInfo {
                id: session_id.clone(),
                created_at: chrono::Utc::now(),
            });
            
            Ok(Response::new(SessionResponse { session_id }))
        }
        
        async fn disk_usage(&self, _request: Request<DiskUsageRequest>) -> Result<Response<DiskUsageResponse>, Status> {
            Ok(Response::new(DiskUsageResponse {
                record: vec![],
            }))
        }
        
        async fn list_workers(&self, _request: Request<ListWorkersRequest>) -> Result<Response<ListWorkersResponse>, Status> {
            Ok(Response::new(ListWorkersResponse {
                record: vec![],
            }))
        }
        
        async fn prune(&self, _request: Request<PruneRequest>) -> Result<Response<PruneResponse>, Status> {
            Ok(Response::new(PruneResponse {}))
        }
        
        async fn info(&self, _request: Request<InfoRequest>) -> Result<Response<InfoResponse>, Status> {
            Ok(Response::new(InfoResponse {
                buildkit_version: "0.1.0".to_string(),
                capabilities: vec![],
            }))
        }
    }
}

// Worker service implementation
mod worker {
    use super::*;
    use v1::{
        AllocateRequest, AllocateResponse,
        FetchRequest, FetchResponse,
        ReadRequest, ReadResponse,
        WriteRequest, WriteResponse,
        StatRequest, StatResponse,
        ListRequest, ListResponse,
        DeleteRequest, DeleteResponse,
    };
    
    #[derive(Clone)]
    pub struct WorkerService;
    
    impl WorkerService {
        pub fn new() -> Self {
            Self
        }
    }
    
    #[tonic::async_trait]
    impl WorkerTrait for WorkerService {
        async fn allocate(&self, _request: Request<AllocateRequest>) -> Result<Response<AllocateResponse>, Status> {
            Ok(Response::new(AllocateResponse {}))
        }
        
        async fn fetch(&self, _request: Request<FetchRequest>) -> Result<Response<FetchResponse>, Status> {
            Ok(Response::new(FetchResponse {}))
        }
        
        async fn read(&self, _request: Request<ReadRequest>) -> Result<Response<ReadResponse>, Status> {
            Ok(Response::new(ReadResponse {}))
        }
        
        async fn write(&self, _request: Request<WriteRequest>) -> Result<Response<WriteResponse>, Status> {
            Ok(Response::new(WriteResponse {}))
        }
        
        async fn stat(&self, _request: Request<StatRequest>) -> Result<Response<StatResponse>, Status> {
            Ok(Response::new(StatResponse {}))
        }
        
        async fn list(&self, _request: Request<ListRequest>) -> Result<Response<ListResponse>, Status> {
            Ok(Response::new(ListResponse {}))
        }
        
        async fn delete(&self, _request: Request<DeleteRequest>) -> Result<Response<DeleteResponse>, Status> {
            Ok(Response::new(DeleteResponse {}))
        }
    }
}

// Frontend service implementation
mod frontend {
    use super::*;
    use v1::{
        SolveRequest, SolveResponse,
    };
    use rustos_buildkit_frontend::Frontend;
    use rustos_buildkit_backend::Backend;
    
    #[derive(Clone)]
    pub struct FrontendService {
        backend: Arc<Backend>,
    }
    
    impl FrontendService {
        pub fn new(backend: Arc<Backend>) -> Self {
            Self { backend }
        }
    }
    
    #[tonic::async_trait]
    impl FrontendTrait for FrontendService {
        async fn solve(&self, request: Request<SolveRequest>) -> Result<Response<SolveResponse>, Status> {
            let req = request.into_inner();
            
            // Convert to internal request
            let solve_req = rustos_buildkit_backend::SolveRequest {
                definition: req.definition.unwrap_or_default(),
                frontend: req.frontend,
                frontend_opt: req.frontend_opt,
                exports: req.exports.into_iter().map(|e| rustos_buildkit_backend::ExportEntry {
                    type_: e.type_,
                    output: e.output,
                    attrs: e.attrs,
                }).collect(),
                cache: rustos_buildkit_backend::CacheConfig::default(),
                session: req.session,
            };
            
            let response = self.backend.solve(&solve_req).await
                .map_err(|e| Status::internal(e.to_string()))?;
            
            Ok(Response::new(SolveResponse {
                result: response.result.map(|r| v1::ResultRef {
                    id: r.id,
                    digest: r.digest,
                }),
                cache: None,
                exporter_response: response.exporter_response,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_grpc_server_creation() {
        // Test structure
    }
}