//! CSI (Container Storage Interface) implementation for rustos-containerd
//! Implements CSI v1.6 spec

pub mod driver;
pub mod identity;
pub mod controller;
pub mod node;

use tonic::{Request, Response, Status};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, debug};
use anyhow::Result;

// Include generated protobuf code
pub mod v1 {
    tonic::include_proto!("csi.v1");
}

use v1::identity_server::Identity as IdentityTrait;
use v1::controller_server::Controller as ControllerTrait;
use v1::node_server::Node as NodeTrait;
use v1::{
    GetPluginInfoRequest, GetPluginInfoResponse,
    GetPluginCapabilitiesRequest, GetPluginCapabilitiesResponse,
    ProbeRequest, ProbeResponse,
    CreateVolumeRequest, CreateVolumeResponse,
    DeleteVolumeRequest, DeleteVolumeResponse,
    ControllerPublishVolumeRequest, ControllerPublishVolumeResponse,
    ControllerUnpublishVolumeRequest, ControllerUnpublishVolumeResponse,
    ValidateVolumeCapabilitiesRequest, ValidateVolumeCapabilitiesResponse,
    ListVolumesRequest, ListVolumesResponse,
    GetCapacityRequest, GetCapacityResponse,
    ControllerGetCapabilitiesRequest, ControllerGetCapabilitiesResponse,
    CreateSnapshotRequest, CreateSnapshotResponse,
    DeleteSnapshotRequest, DeleteSnapshotResponse,
    ListSnapshotsRequest, ListSnapshotsResponse,
    NodeStageVolumeRequest, NodeStageVolumeResponse,
    NodeUnstageVolumeRequest, NodeUnstageVolumeResponse,
    NodePublishVolumeRequest, NodePublishVolumeResponse,
    NodeUnpublishVolumeRequest, NodeUnpublishVolumeResponse,
    NodeGetVolumeStatsRequest, NodeGetVolumeStatsResponse,
    NodeExpandVolumeRequest, NodeExpandVolumeResponse,
    NodeGetCapabilitiesRequest, NodeGetCapabilitiesResponse,
    NodeGetInfoRequest, NodeGetInfoResponse,
};

/// CSI driver metadata
#[derive(Debug, Clone)]
pub struct DriverInfo {
    pub name: String,
    pub version: String,
    pub node_id: String,
}

/// CSI service combining all CSI services
pub struct CsiService {
    driver_info: DriverInfo,
    identity: identity::IdentityService,
    controller: controller::ControllerService,
    node: node::NodeService,
}

impl CsiService {
    pub async fn new(config: &crate::config::CsiConfig) -> Result<Self> {
        let driver_info = DriverInfo {
            name: "rustos-containerd.csi".to_string(),
            version: "0.1.0".to_string(),
            node_id: gethostname::gethostname().to_string_lossy().to_string(),
        };
        
        let identity = identity::IdentityService::new(driver_info.clone());
        let controller = controller::ControllerService::new(config.plugin_dir.clone()).await?;
        let node = node::NodeService::new(config.registration_dir.clone(), driver_info.node_id.clone()).await?;
        
        Ok(Self {
            driver_info,
            identity,
            controller,
            node,
        })
    }
    
    pub fn into_identity_server(self) -> v1::identity_server::IdentityServer<identity::IdentityService> {
        v1::identity_server::IdentityServer::new(self.identity)
    }
    
    pub fn into_controller_server(self) -> v1::controller_server::ControllerServer<controller::ControllerService> {
        v1::controller_server::ControllerServer::new(self.controller)
    }
    
    pub fn into_node_server(self) -> v1::node_server::NodeServer<node::NodeService> {
        v1::node_server::NodeServer::new(self.node)
    }
}

// Identity service implementation
mod identity {
    use super::*;
    use v1::identity_server::Identity;
    
    pub struct IdentityService {
        driver_info: DriverInfo,
    }
    
    impl IdentityService {
        pub fn new(driver_info: DriverInfo) -> Self {
            Self { driver_info }
        }
    }
    
    #[tonic::async_trait]
    impl Identity for IdentityService {
        async fn get_plugin_info(&self, _request: Request<GetPluginInfoRequest>) -> Result<Response<GetPluginInfoResponse>, Status> {
            Ok(Response::new(GetPluginInfoResponse {
                name: self.driver_info.name.clone(),
                vendor_version: self.driver_info.version.clone(),
                manifest: Default::default(),
            }))
        }
        
        async fn get_plugin_capabilities(&self, _request: Request<GetPluginCapabilitiesRequest>) -> Result<Response<GetPluginCapabilitiesResponse>, Status> {
            Ok(Response::new(GetPluginCapabilitiesResponse {
                capabilities: vec![
                    v1::PluginCapability {
                        r#type: Some(v1::plugin_capability::Type::Service(v1::plugin_capability::Service {
                            r#type: v1::plugin_capability::service::Type::ControllerService as i32,
                        })),
                    },
                    v1::PluginCapability {
                        r#type: Some(v1::plugin_capability::Type::Service(v1::plugin_capability::Service {
                            r#type: v1::plugin_capability::service::Type::NodeService as i32,
                        })),
                    },
                ],
            }))
        }
        
        async fn probe(&self, _request: Request<ProbeRequest>) -> Result<Response<ProbeResponse>, Status> {
            Ok(Response::new(ProbeResponse {
                ready: Some(v1::probe_response::Ready { ready: true }),
            }))
        }
    }
}

// Controller service implementation
mod controller {
    use super::*;
    use v1::controller_server::Controller;
    use std::collections::HashMap;
    use std::path::PathBuf;
    
    pub struct ControllerService {
        volumes: Arc<RwLock<HashMap<String, v1::Volume>>>,
        snapshots: Arc<RwLock<HashMap<String, v1::Snapshot>>>,
        plugin_dir: PathBuf,
    }
    
    impl ControllerService {
        pub async fn new(plugin_dir: PathBuf) -> Result<Self> {
            tokio::fs::create_dir_all(&plugin_dir).await?;
            Ok(Self {
                volumes: Arc::new(RwLock::new(HashMap::new())),
                snapshots: Arc::new(RwLock::new(HashMap::new())),
                plugin_dir,
            })
        }
    }
    
    #[tonic::async_trait]
    impl Controller for ControllerService {
        async fn create_volume(&self, request: Request<CreateVolumeRequest>) -> Result<Response<CreateVolumeResponse>, Status> {
            let req = request.into_inner();
            let volume_id = uuid::Uuid::new_v4().to_string();
            
            let volume = v1::Volume {
                volume_id: volume_id.clone(),
                capacity_bytes: req.capacity_range.as_ref().map(|c| c.required_bytes).unwrap_or(0),
                volume_context: req.parameters.clone(),
                content_source: req.volume_content_source.clone(),
                accessible_topology: vec![],
            };
            
            self.volumes.write().await.insert(volume_id.clone(), volume.clone());
            
            Ok(Response::new(CreateVolumeResponse { volume: Some(volume) }))
        }
        
        async fn delete_volume(&self, request: Request<DeleteVolumeRequest>) -> Result<Response<DeleteVolumeResponse>, Status> {
            let req = request.into_inner();
            self.volumes.write().await.remove(&req.volume_id);
            Ok(Response::new(DeleteVolumeResponse {}))
        }
        
        async fn controller_publish_volume(&self, request: Request<ControllerPublishVolumeRequest>) -> Result<Response<ControllerPublishVolumeResponse>, Status> {
            let req = request.into_inner();
            let mut publish_context = HashMap::new();
            publish_context.insert("device".to_string(), format!("/dev/{}", req.volume_id));
            Ok(Response::new(ControllerPublishVolumeResponse { publish_context }))
        }
        
        async fn controller_unpublish_volume(&self, request: Request<ControllerUnpublishVolumeRequest>) -> Result<Response<ControllerUnpublishVolumeResponse>, Status> {
            Ok(Response::new(ControllerUnpublishVolumeResponse {}))
        }
        
        async fn validate_volume_capabilities(&self, request: Request<ValidateVolumeCapabilitiesRequest>) -> Result<Response<ValidateVolumeCapabilitiesResponse>, Status> {
            let req = request.into_inner();
            let mut confirmed = req.volume_capabilities.clone();
            for cap in &mut confirmed {
                cap.mount = Some(v1::VolumeCapability_MountVolume {
                    fs_type: cap.mount.as_ref().map(|m| m.fs_type.clone()).unwrap_or_default(),
                    mount_flags: cap.mount.as_ref().map(|m| m.mount_flags.clone()).unwrap_or_default(),
                });
            }
            Ok(Response::new(ValidateVolumeCapabilitiesResponse {
                confirmed: Some(v1::validate_volume_capabilities_response::Confirmed {
                    volume_capabilities: confirmed,
                    volume_context: Default::default(),
                }),
            }))
        }
        
        async fn list_volumes(&self, request: Request<ListVolumesRequest>) -> Result<Response<ListVolumesResponse>, Status> {
            let req = request.into_inner();
            let volumes = self.volumes.read().await;
            let entries: Vec<_> = volumes.values().cloned().collect();
            Ok(Response::new(ListVolumesResponse {
                entries: entries.into_iter().map(|v| v1::list_volumes_response::Entry {
                    volume: Some(v),
                    status: None,
                }).collect(),
                next_token: String::new(),
            }))
        }
        
        async fn get_capacity(&self, request: Request<GetCapacityRequest>) -> Result<Response<GetCapacityResponse>, Status> {
            Ok(Response::new(GetCapacityResponse {
                available_capacity: 100 * 1024 * 1024 * 1024, // 100GB
            }))
        }
        
        async fn controller_get_capabilities(&self, _request: Request<ControllerGetCapabilitiesRequest>) -> Result<Response<ControllerGetCapabilitiesResponse>, Status> {
            Ok(Response::new(ControllerGetCapabilitiesResponse {
                capabilities: vec![
                    v1::ControllerServiceCapability {
                        r#type: Some(v1::controller_service_capability::Type::Rpc(v1::controller_service_capability::Rpc {
                            r#type: v1::controller_service_capability::rpc::Type::CreateVolume as i32,
                        })),
                    },
                    v1::ControllerServiceCapability {
                        r#type: Some(v1::controller_service_capability::Type::Rpc(v1::controller_service_capability::Rpc {
                            r#type: v1::controller_service_capability::rpc::Type::DeleteVolume as i32,
                        })),
                    },
                    v1::ControllerServiceCapability {
                        r#type: Some(v1::controller_service_capability::Type::Rpc(v1::controller_service_capability::Rpc {
                            r#type: v1::controller_service_capability::rpc::Type::ControllerPublishVolume as i32,
                        })),
                    },
                    v1::ControllerServiceCapability {
                        r#type: Some(v1::controller_service_capability::Type::Rpc(v1::controller_service_capability::Rpc {
                            r#type: v1::controller_service_capability::rpc::Type::ControllerUnpublishVolume as i32,
                        })),
                    },
                    v1::ControllerServiceCapability {
                        r#type: Some(v1::controller_service_capability::Type::Rpc(v1::controller_service_capability::Rpc {
                            r#type: v1::controller_service_capability::rpc::Type::ListVolumes as i32,
                        })),
                    },
                    v1::ControllerServiceCapability {
                        r#type: Some(v1::controller_service_capability::Type::Rpc(v1::controller_service_capability::Rpc {
                            r#type: v1::controller_service_capability::rpc::Type::GetCapacity as i32,
                        })),
                    },
                ],
            }))
        }
        
        async fn create_snapshot(&self, request: Request<CreateSnapshotRequest>) -> Result<Response<CreateSnapshotResponse>, Status> {
            let req = request.into_inner();
            let snapshot_id = uuid::Uuid::new_v4().to_string();
            
            let snapshot = v1::Snapshot {
                snapshot_id: snapshot_id.clone(),
                source_volume_id: req.source_volume_id.clone(),
                creation_time: Some(prost_types::Timestamp::now()),
                size_bytes: 0,
                ready_to_use: true,
            };
            
            self.snapshots.write().await.insert(snapshot_id.clone(), snapshot.clone());
            Ok(Response::new(CreateSnapshotResponse { snapshot: Some(snapshot) }))
        }
        
        async fn delete_snapshot(&self, request: Request<DeleteSnapshotRequest>) -> Result<Response<DeleteSnapshotResponse>, Status> {
            let req = request.into_inner();
            self.snapshots.write().await.remove(&req.snapshot_id);
            Ok(Response::new(DeleteSnapshotResponse {}))
        }
        
        async fn list_snapshots(&self, request: Request<ListSnapshotsRequest>) -> Result<Response<ListSnapshotsResponse>, Status> {
            let snapshots = self.snapshots.read().await;
            let entries: Vec<_> = snapshots.values().cloned().collect();
            Ok(Response::new(ListSnapshotsResponse {
                entries: entries.into_iter().map(|s| s).collect(),
                next_token: String::new(),
            }))
        }
    }
}

// Node service implementation
mod node {
    use super::*;
    use v1::node_server::Node;
    use std::collections::HashMap;
    use std::path::PathBuf;
    
    pub struct NodeService {
        node_id: String,
        staged_volumes: Arc<RwLock<HashMap<String, StagedVolume>>>,
        published_volumes: Arc<RwLock<HashMap<String, PublishedVolume>>>,
        registration_dir: PathBuf,
    }
    
    #[derive(Debug, Clone)]
    struct StagedVolume {
        volume_id: String,
        target_path: String,
        capabilities: v1::VolumeCapability,
    }
    
    #[derive(Debug, Clone)]
    struct PublishedVolume {
        volume_id: String,
        target_path: String,
    }
    
    impl NodeService {
        pub async fn new(registration_dir: PathBuf, node_id: String) -> Result<Self> {
            tokio::fs::create_dir_all(&registration_dir).await?;
            Ok(Self {
                node_id,
                staged_volumes: Arc::new(RwLock::new(HashMap::new())),
                published_volumes: Arc::new(RwLock::new(HashMap::new())),
                registration_dir,
            })
        }
    }
    
    #[tonic::async_trait]
    impl Node for NodeService {
        async fn node_stage_volume(&self, request: Request<NodeStageVolumeRequest>) -> Result<Response<NodeStageVolumeResponse>, Status> {
            let req = request.into_inner();
            let key = format!("{}:{}", req.volume_id, req.staging_target_path);
            
            self.staged_volumes.write().await.insert(key.clone(), StagedVolume {
                volume_id: req.volume_id.clone(),
                target_path: req.staging_target_path.clone(),
                capabilities: req.volume_capability.clone().unwrap_or_default(),
            });
            
            Ok(Response::new(NodeStageVolumeResponse {}))
        }
        
        async fn node_unstage_volume(&self, request: Request<NodeUnstageVolumeRequest>) -> Result<Response<NodeUnstageVolumeResponse>, Status> {
            let req = request.into_inner();
            let key = format!("{}:{}", req.volume_id, req.staging_target_path);
            self.staged_volumes.write().await.remove(&key);
            Ok(Response::new(NodeUnstageVolumeResponse {}))
        }
        
        async fn node_publish_volume(&self, request: Request<NodePublishVolumeRequest>) -> Result<Response<NodePublishVolumeResponse>, Status> {
            let req = request.into_inner();
            let key = format!("{}:{}", req.volume_id, req.target_path);
            
            self.published_volumes.write().await.insert(key.clone(), PublishedVolume {
                volume_id: req.volume_id.clone(),
                target_path: req.target_path.clone(),
            });
            
            Ok(Response::new(NodePublishVolumeResponse {}))
        }
        
        async fn node_unpublish_volume(&self, request: Request<NodeUnpublishVolumeRequest>) -> Result<Response<NodeUnpublishVolumeResponse>, Status> {
            let req = request.into_inner();
            let key = format!("{}:{}", req.volume_id, req.target_path);
            self.published_volumes.write().await.remove(&key);
            Ok(Response::new(NodeUnpublishVolumeResponse {}))
        }
        
        async fn node_get_volume_stats(&self, request: Request<NodeGetVolumeStatsRequest>) -> Result<Response<NodeGetVolumeStatsResponse>, Status> {
            Ok(Response::new(NodeGetVolumeStatsResponse {
                usage: vec![
                    v1::VolumeUsage {
                        unit: v1::volume_usage::Unit::Bytes as i32,
                        available: 50 * 1024 * 1024 * 1024,
                        total: 100 * 1024 * 1024 * 1024,
                        used: 50 * 1024 * 1024 * 1024,
                    }
                ],
            }))
        }
        
        async fn node_expand_volume(&self, request: Request<NodeExpandVolumeRequest>) -> Result<Response<NodeExpandVolumeResponse>, Status> {
            Ok(Response::new(NodeExpandVolumeResponse {
                capacity_bytes: request.into_inner().capacity_range.as_ref().map(|c| c.required_bytes).unwrap_or(0),
            }))
        }
        
        async fn node_get_capabilities(&self, _request: Request<NodeGetCapabilitiesRequest>) -> Result<Response<NodeGetCapabilitiesResponse>, Status> {
            Ok(Response::new(NodeGetCapabilitiesResponse {
                capabilities: vec![
                    v1::NodeServiceCapability {
                        r#type: Some(v1::node_service_capability::Type::Rpc(v1::node_service_capability::Rpc {
                            r#type: v1::node_service_capability::rpc::Type::NodeStageVolume as i32,
                        })),
                    },
                    v1::NodeServiceCapability {
                        r#type: Some(v1::node_service_capability::Type::Rpc(v1::node_service_capability::Rpc {
                            r#type: v1::node_service_capability::rpc::Type::NodeUnstageVolume as i32,
                        })),
                    },
                    v1::NodeServiceCapability {
                        r#type: Some(v1::node_service_capability::Type::Rpc(v1::node_service_capability::Rpc {
                            r#type: v1::node_service_capability::rpc::Type::NodePublishVolume as i32,
                        })),
                    },
                    v1::NodeServiceCapability {
                        r#type: Some(v1::node_service_capability::Type::Rpc(v1::node_service_capability::Rpc {
                            r#type: v1::node_service_capability::rpc::Type::NodeUnpublishVolume as i32,
                        })),
                    },
                    v1::NodeServiceCapability {
                        r#type: Some(v1::node_service_capability::Type::Rpc(v1::node_service_capability::Rpc {
                            r#type: v1::node_service_capability::rpc::Type::NodeGetVolumeStats as i32,
                        })),
                    },
                    v1::NodeServiceCapability {
                        r#type: Some(v1::node_service_capability::Type::Rpc(v1::node_service_capability::Rpc {
                            r#type: v1::node_service_capability::rpc::Type::NodeExpandVolume as i32,
                        })),
                    },
                ],
            }))
        }
        
        async fn node_get_info(&self, _request: Request<NodeGetInfoRequest>) -> Result<Response<NodeGetInfoResponse>, Status> {
            Ok(Response::new(NodeGetInfoResponse {
                node_id: self.node_id.clone(),
                max_volumes_per_node: 100,
                accessible_topology: None,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_csi_service_creation() {
        // Test structure
    }
}