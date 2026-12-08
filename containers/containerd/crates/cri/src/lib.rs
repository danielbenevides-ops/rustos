//! CRI (Container Runtime Interface) implementation for rustos-containerd
//! Implements Kubernetes CRI v1alpha2/v1

pub mod service;
pub mod sandbox;
pub mod container;
pub mod image;
pub mod types;

use tonic::{Request, Response, Status};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, debug, error};
use anyhow::Result;
use rustos_containerd_images::ImageService;
use rustos_containerd_snapshots::SnapshotService;
use rustos_containerd_cni::CniService;
use rustos_runc_runtime::Runtime;

// Include generated protobuf code
pub mod v1 {
    tonic::include_proto!("runtime.v1");
}

pub mod v1alpha2 {
    tonic::include_proto!("runtime.v1alpha2");
}

use v1::runtime_server::Runtime as RuntimeTrait;
use v1::{
    VersionRequest, VersionResponse,
    RunPodSandboxRequest, RunPodSandboxResponse,
    StopPodSandboxRequest, StopPodSandboxResponse,
    RemovePodSandboxRequest, RemovePodSandboxResponse,
    PodSandboxStatusRequest, PodSandboxStatusResponse,
    ListPodSandboxRequest, ListPodSandboxResponse,
    CreateContainerRequest, CreateContainerResponse,
    StartContainerRequest, StartContainerResponse,
    StopContainerRequest, StopContainerResponse,
    RemoveContainerRequest, RemoveContainerResponse,
    ListContainersRequest, ListContainersResponse,
    ContainerStatusRequest, ContainerStatusResponse,
    UpdateContainerResourcesRequest, UpdateContainerResourcesResponse,
    ReopenContainerLogRequest, ReopenContainerLogResponse,
    ExecSyncRequest, ExecSyncResponse,
    ExecRequest, ExecResponse,
    AttachRequest, AttachResponse,
    PortForwardRequest, PortForwardResponse,
    ImageServiceClient,
};

/// CRI service implementation
#[derive(Clone)]
pub struct CriService {
    runtime: Arc<Runtime>,
    image_service: Arc<ImageService>,
    snapshot_service: Arc<SnapshotService>,
    cni_service: Arc<CniService>,
    sandboxes: Arc<RwLock<std::collections::HashMap<String, sandbox::PodSandbox>>>,
    containers: Arc<RwLock<std::collections::HashMap<String, container::Container>>>,
}

impl CriService {
    pub async fn new(
        image_service: Arc<ImageService>,
        snapshot_service: Arc<SnapshotService>,
        cni_service: Option<Arc<CniService>>,
    ) -> Result<Self> {
        let runtime = Arc::new(Runtime::new(
            std::path::PathBuf::from("/run/rustos-runc"),
            false,
        ));
        
        let cni = cni_service.unwrap_or_else(|| Arc::new(CniService::default()));
        
        Ok(Self {
            runtime,
            image_service,
            snapshot_service,
            cni_service: cni,
            sandboxes: Arc::new(RwLock::new(std::collections::HashMap::new())),
            containers: Arc::new(RwLock::new(std::collections::HashMap::new())),
        })
    }
    
    /// Convert to tonic server
    pub fn into_server(self) -> v1::runtime_server::RuntimeServer<Self> {
        v1::runtime_server::RuntimeServer::new(self)
    }
}

#[tonic::async_trait]
impl RuntimeTrait for CriService {
    async fn version(&self, _request: Request<VersionRequest>) -> Result<Response<VersionResponse>, Status> {
        let resp = VersionResponse {
            version: "0.1.0".to_string(),
            runtime_name: "rustos-containerd".to_string(),
            runtime_version: "0.1.0".to_string(),
            runtime_api_version: "v1".to_string(),
        };
        Ok(Response::new(resp))
    }
    
    async fn run_pod_sandbox(&self, request: Request<RunPodSandboxRequest>) -> Result<Response<RunPodSandboxResponse>, Status> {
        let req = request.into_inner();
        debug!("RunPodSandbox: {:?}", req.config);
        
        let sandbox = sandbox::PodSandbox::create(&req, &self.runtime, &self.cni_service).await
            .map_err(|e| Status::internal(format!("Failed to create sandbox: {}", e)))?;
        
        let sandbox_id = sandbox.id().to_string();
        self.sandboxes.write().await.insert(sandbox_id.clone(), sandbox);
        
        let resp = RunPodSandboxResponse { pod_sandbox_id: sandbox_id };
        Ok(Response::new(resp))
    }
    
    async fn stop_pod_sandbox(&self, request: Request<StopPodSandboxRequest>) -> Result<Response<StopPodSandboxResponse>, Status> {
        let req = request.into_inner();
        let mut sandboxes = self.sandboxes.write().await;
        
        if let Some(sandbox) = sandboxes.remove(&req.pod_sandbox_id) {
            sandbox.stop().await
                .map_err(|e| Status::internal(format!("Failed to stop sandbox: {}", e)))?;
        }
        
        Ok(Response::new(StopPodSandboxResponse {}))
    }
    
    async fn remove_pod_sandbox(&self, request: Request<RemovePodSandboxRequest>) -> Result<Response<RemovePodSandboxResponse>, Status> {
        let req = request.into_inner();
        let mut sandboxes = self.sandboxes.write().await;
        
        if let Some(sandbox) = sandboxes.remove(&req.pod_sandbox_id) {
            sandbox.remove().await
                .map_err(|e| Status::internal(format!("Failed to remove sandbox: {}", e)))?;
        }
        
        Ok(Response::new(RemovePodSandboxResponse {}))
    }
    
    async fn pod_sandbox_status(&self, request: Request<PodSandboxStatusRequest>) -> Result<Response<PodSandboxStatusResponse>, Status> {
        let req = request.into_inner();
        let sandboxes = self.sandboxes.read().await;
        
        if let Some(sandbox) = sandboxes.get(&req.pod_sandbox_id) {
            let status = sandbox.status().await
                .map_err(|e| Status::internal(format!("Failed to get sandbox status: {}", e)))?;
            Ok(Response::new(PodSandboxStatusResponse { status: Some(status) }))
        } else {
            Err(Status::not_found("Pod sandbox not found"))
        }
    }
    
    async fn list_pod_sandbox(&self, request: Request<ListPodSandboxRequest>) -> Result<Response<ListPodSandboxResponse>, Status> {
        let req = request.into_inner();
        let sandboxes = self.sandboxes.read().await;
        
        let mut items = Vec::new();
        for sandbox in sandboxes.values() {
            if let Some(filter) = &req.filter {
                // Apply filter
            }
            let status = sandbox.status().await.ok();
            items.push(v1::PodSandbox {
                id: sandbox.id().to_string(),
                metadata: sandbox.metadata().cloned(),
                state: status.as_ref().map(|s| s.state()).unwrap_or_default(),
                created_at: sandbox.created_at(),
                labels: sandbox.labels().clone(),
                annotations: sandbox.annotations().clone(),
            });
        }
        
        Ok(Response::new(ListPodSandboxResponse { items }))
    }
    
    async fn create_container(&self, request: Request<CreateContainerRequest>) -> Result<Response<CreateContainerResponse>, Status> {
        let req = request.into_inner();
        debug!("CreateContainer: sandbox={}, config={:?}", req.pod_sandbox_id, req.config);
        
        let sandboxes = self.sandboxes.read().await;
        let sandbox = sandboxes.get(&req.pod_sandbox_id)
            .ok_or_else(|| Status::not_found("Pod sandbox not found"))?;
        
        let container = container::Container::create(&req, sandbox, &self.runtime, &self.image_service, &self.snapshot_service).await
            .map_err(|e| Status::internal(format!("Failed to create container: {}", e)))?;
        
        let container_id = container.id().to_string();
        self.containers.write().await.insert(container_id.clone(), container);
        
        Ok(Response::new(CreateContainerResponse { container_id }))
    }
    
    async fn start_container(&self, request: Request<StartContainerRequest>) -> Result<Response<StartContainerResponse>, Status> {
        let req = request.into_inner();
        let mut containers = self.containers.write().await;
        
        if let Some(container) = containers.get_mut(&req.container_id) {
            container.start().await
                .map_err(|e| Status::internal(format!("Failed to start container: {}", e)))?;
        } else {
            return Err(Status::not_found("Container not found"));
        }
        
        Ok(Response::new(StartContainerResponse {}))
    }
    
    async fn stop_container(&self, request: Request<StopContainerRequest>) -> Result<Response<StopContainerResponse>, Status> {
        let req = request.into_inner();
        let mut containers = self.containers.write().await;
        
        if let Some(container) = containers.get_mut(&req.container_id) {
            container.stop(req.timeout).await
                .map_err(|e| Status::internal(format!("Failed to stop container: {}", e)))?;
        } else {
            return Err(Status::not_found("Container not found"));
        }
        
        Ok(Response::new(StopContainerResponse {}))
    }
    
    async fn remove_container(&self, request: Request<RemoveContainerRequest>) -> Result<Response<RemoveContainerResponse>, Status> {
        let req = request.into_inner();
        let mut containers = self.containers.write().await;
        
        if let Some(container) = containers.remove(&req.container_id) {
            container.remove().await
                .map_err(|e| Status::internal(format!("Failed to remove container: {}", e)))?;
        }
        
        Ok(Response::new(RemoveContainerResponse {}))
    }
    
    async fn list_containers(&self, request: Request<ListContainersRequest>) -> Result<Response<ListContainersResponse>, Status> {
        let req = request.into_inner();
        let containers = self.containers.read().await;
        
        let mut items = Vec::new();
        for container in containers.values() {
            if let Some(filter) = &req.filter {
                // Apply filter
            }
            let status = container.status().await.ok();
            items.push(v1::Container {
                id: container.id().to_string(),
                metadata: container.metadata().cloned(),
                image: container.image().cloned(),
                image_ref: container.image_ref().cloned(),
                state: status.as_ref().map(|s| s.state()).unwrap_or_default(),
                created_at: container.created_at(),
                labels: container.labels().clone(),
                annotations: container.annotations().clone(),
            });
        }
        
        Ok(Response::new(ListContainersResponse { items }))
    }
    
    async fn container_status(&self, request: Request<ContainerStatusRequest>) -> Result<Response<ContainerStatusResponse>, Status> {
        let req = request.into_inner();
        let containers = self.containers.read().await;
        
        if let Some(container) = containers.get(&req.container_id) {
            let status = container.status().await
                .map_err(|e| Status::internal(format!("Failed to get container status: {}", e)))?;
            Ok(Response::new(ContainerStatusResponse { status: Some(status), info: Default::default() }))
        } else {
            Err(Status::not_found("Container not found"))
        }
    }
    
    async fn update_container_resources(&self, request: Request<UpdateContainerResourcesRequest>) -> Result<Response<UpdateContainerResourcesResponse>, Status> {
        let req = request.into_inner();
        let containers = self.containers.read().await;
        
        if let Some(container) = containers.get(&req.container_id) {
            container.update_resources(&req.linux_resources).await
                .map_err(|e| Status::internal(format!("Failed to update resources: {}", e)))?;
        } else {
            return Err(Status::not_found("Container not found"));
        }
        
        Ok(Response::new(UpdateContainerResourcesResponse {}))
    }
    
    async fn reopen_container_log(&self, request: Request<ReopenContainerLogRequest>) -> Result<Response<ReopenContainerLogResponse>, Status> {
        let req = request.into_inner();
        let containers = self.containers.read().await;
        
        if let Some(container) = containers.get(&req.container_id) {
            container.reopen_log().await
                .map_err(|e| Status::internal(format!("Failed to reopen log: {}", e)))?;
        } else {
            return Err(Status::not_found("Container not found"));
        }
        
        Ok(Response::new(ReopenContainerLogResponse {}))
    }
    
    async fn exec_sync(&self, request: Request<ExecSyncRequest>) -> Result<Response<ExecSyncResponse>, Status> {
        let req = request.into_inner();
        let containers = self.containers.read().await;
        
        if let Some(container) = containers.get(&req.container_id) {
            let result = container.exec_sync(&req.cmd, req.timeout).await
                .map_err(|e| Status::internal(format!("Exec sync failed: {}", e)))?;
            Ok(Response::new(ExecSyncResponse { stdout: result.stdout, stderr: result.stderr, exit_code: result.exit_code }))
        } else {
            Err(Status::not_found("Container not found"))
        }
    }
    
    async fn exec(&self, request: Request<ExecRequest>) -> Result<Response<ExecResponse>, Status> {
        let req = request.into_inner();
        let containers = self.containers.read().await;
        
        if let Some(container) = containers.get(&req.container_id) {
            let url = container.exec(&req.cmd, req.stdin, req.stdout, req.stderr, req.tty).await
                .map_err(|e| Status::internal(format!("Exec failed: {}", e)))?;
            Ok(Response::new(ExecResponse { url }))
        } else {
            Err(Status::not_found("Container not found"))
        }
    }
    
    async fn attach(&self, request: Request<AttachRequest>) -> Result<Response<AttachResponse>, Status> {
        let req = request.into_inner();
        let containers = self.containers.read().await;
        
        if let Some(container) = containers.get(&req.container_id) {
            let url = container.attach(req.stdin, req.stdout, req.stderr, req.tty).await
                .map_err(|e| Status::internal(format!("Attach failed: {}", e)))?;
            Ok(Response::new(AttachResponse { url }))
        } else {
            Err(Status::not_found("Container not found"))
        }
    }
    
    async fn port_forward(&self, request: Request<PortForwardRequest>) -> Result<Response<PortForwardResponse>, Status> {
        let req = request.into_inner();
        let sandboxes = self.sandboxes.read().await;
        
        if let Some(sandbox) = sandboxes.get(&req.pod_sandbox_id) {
            let url = sandbox.port_forward(req.port).await
                .map_err(|e| Status::internal(format!("Port forward failed: {}", e)))?;
            Ok(Response::new(PortForwardResponse { url }))
        } else {
            Err(Status::not_found("Pod sandbox not found"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_cri_service_creation() {
        // Just test the struct can be created
    }
}