//! Wasmtime Configuration

use std::path::PathBuf;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Wasmtime configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WasmtimeConfig {
    pub wasmtime: WasmtimeSettings,
    pub runtime: RuntimeSettings,
    pub wasi: WasiSettings,
    pub oci: OciSettings,
    pub cranelift: CraneliftSettings,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WasmtimeSettings {
    pub cranelift_opt_level: String,
    pub cranelift_debug_verifier: bool,
    pub cranelift_nan_canonicalization: bool,
    pub wasi: bool,
    pub wasi_preview1: bool,
    pub wasi_preview2: bool,
    pub features: Vec<String>,
    pub cache_config: String,
    pub cache_directory: PathBuf,
    pub max_wasm_stack: u32,
    pub max_wasm_memory: u64,
    pub max_wasm_table_size: u32,
    pub profiling_strategy: String,
    pub profiler: bool,
    pub consume_fuel: bool,
    pub epoch_interruption: bool,
    pub component_model: bool,
    pub component_model_async: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RuntimeSettings {
    pub max_core_instances: u32,
    pub max_component_instances: u32,
    pub async_stack_size: u64,
    pub memory_init_cow: bool,
    pub memory_guard_size: u64,
    pub dynamic_memory_guard_size: u64,
    pub allow_host_functions: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WasiSettings {
    pub inherit_network: bool,
    pub inherit_env: bool,
    pub inherit_stdio: bool,
    pub preopened_directories: Vec<String>,
    pub env_vars: Vec<String>,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OciSettings {
    pub runtime_type: String,
    pub runtime_root: PathBuf,
    pub socket_path: PathBuf,
    pub required_annotations: Vec<String>,
    pub default_entrypoint: String,
    pub runtime_config: OciRuntimeConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OciRuntimeConfig {
    pub default_env: Vec<String>,
    pub default_memory_limit: String,
    pub default_cpu_limit: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CraneliftSettings {
    pub opt_level: String,
    pub debug_verifier: bool,
    pub nan_canonicalization: bool,
    pub is_pic: bool,
    pub enable_simd: bool,
    pub enable_relaxed_simd: bool,
    pub enable_tail_call: bool,
    pub enable_threads: bool,
    pub enable_reference_types: bool,
    pub enable_bulk_memory: bool,
    pub enable_gc: bool,
    pub enable_function_references: bool,
    pub enable_component_model: bool,
}

impl Default for WasmtimeConfig {
    fn default() -> Self {
        Self {
            wasmtime: WasmtimeSettings {
                cranelift_opt_level: "speed".to_string(),
                cranelift_debug_verifier: false,
                cranelift_nan_canonicalization: true,
                wasi: true,
                wasi_preview1: true,
                wasi_preview2: true,
                features: vec![
                    "threads".to_string(),
                    "reference-types".to_string(),
                    "bulk-memory".to_string(),
                    "simd".to_string(),
                    "relaxed-simd".to_string(),
                    "tail-call".to_string(),
                    "function-references".to_string(),
                    "gc".to_string(),
                    "component-model".to_string(),
                    "component-model-async".to_string(),
                ],
                cache_config: "directory".to_string(),
                cache_directory: "/run/user/1000/wasmtime/cache".into(),
                max_wasm_stack: 524288,
                max_wasm_memory: 1073741824,
                max_wasm_table_size: 10000,
                profiling_strategy: "jitdump".to_string(),
                profiler: false,
                consume_fuel: false,
                epoch_interruption: false,
                component_model: true,
                component_model_async: true,
            },
            runtime: RuntimeSettings {
                max_core_instances: 100,
                max_component_instances: 50,
                async_stack_size: 1048576,
                memory_init_cow: true,
                memory_guard_size: 65536,
                dynamic_memory_guard_size: 65536,
                allow_host_functions: true,
            },
            wasi: WasiSettings {
                inherit_network: false,
                inherit_env: false,
                inherit_stdio: true,
                preopened_directories: vec![
                    "/tmp:/tmp".to_string(),
                    "/home:/home".to_string(),
                    "/var:/var".to_string(),
                ],
                env_vars: vec![
                    "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string(),
                    "HOME=/home/wasm".to_string(),
                    "USER=wasm".to_string(),
                ],
                args: vec![],
            },
            oci: OciSettings {
                runtime_type: "oci".to_string(),
                runtime_root: "/run/user/1000/wasmtime".into(),
                socket_path: "/run/user/1000/wasmtime/wasmtime.sock".into(),
                required_annotations: vec![
                    "module.wasm.image/variant=wasm".to_string(),
                    "module.wasm.image/entrypoint".to_string(),
                ],
                default_entrypoint: "_start".to_string(),
                runtime_config: OciRuntimeConfig {
                    default_env: vec![
                        "WASMTIME_BACKTRACE_DETAILS=1".to_string(),
                        "WASMTIME_CRANELIFT_OPT_LEVEL=speed".to_string(),
                    ],
                    default_memory_limit: "1Gi".to_string(),
                    default_cpu_limit: "1000m".to_string(),
                },
            },
            cranelift: CraneliftSettings {
                opt_level: "speed".to_string(),
                debug_verifier: false,
                nan_canonicalization: true,
                is_pic: true,
                enable_simd: true,
                enable_relaxed_simd: true,
                enable_tail_call: true,
                enable_threads: true,
                enable_reference_types: true,
                enable_bulk_memory: true,
                enable_gc: true,
                enable_function_references: true,
                enable_component_model: true,
            },
        }
    }
}

/// Load Wasmtime configuration from file
pub fn load_config(path: &PathBuf) -> Result<WasmtimeConfig> {
    let content = std::fs::read_to_string(path)?;
    let config: WasmtimeConfig = toml::from_str(&content)?;
    Ok(config)
}

/// Save Wasmtime configuration to file
pub fn save_config(config: &WasmtimeConfig, path: &PathBuf) -> Result<()> {
    let content = toml::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Generate default Wasmtime configuration
pub fn generate_default_config() -> String {
    let config = WasmtimeConfig::default();
    toml::to_string_pretty(&config).unwrap()
}