//! Configuration module for RUSTOS Container Integration

pub mod containerd;
pub mod podman;
pub mod registry;
pub mod buildah;
pub mod wasmtime;
pub mod oci_builder;
pub mod cosign;

pub use containerd::Config as ContainerdConfig;
pub use podman::Config as PodmanConfig;
pub use registry::RegistryConfig;
pub use buildah::BuildahConfig;
pub use wasmtime::WasmtimeConfig;
pub use oci_builder::OciBuilderConfig;
pub use cosign::CosignConfig;