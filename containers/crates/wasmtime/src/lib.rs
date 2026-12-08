//! WASM/WASI Runtime for Containers
//! Run WebAssembly modules as containers using wasmtime

pub mod runtime;
pub mod component;
pub mod wasi;
pub mod oci_integration;
pub mod runit_integration;

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;
use wasmtime::{Engine, Store, Module, Instance, Linker};

/// Wasmtime container runtime
pub struct WasmtimeRuntime {
    engine: Engine,
    config: WasmtimeConfig,
}

#[derive(Debug, Clone)]
pub struct WasmtimeConfig {
    pub enable_wasi: bool,
    pub enable_component_model: bool,
    pub max_wasm_stack: usize,
    pub max_wasm_memory: usize,
    pub fuel_consumption: bool,
    pub epoch_interruption: bool,
    pub cache_dir: Option<PathBuf>,
}

impl Default for WasmtimeConfig {
    fn default() -> Self {
        Self {
            enable_wasi: true,
            enable_component_model: true,
            max_wasm_stack: 1024 * 1024, // 1MB
            max_wasm_memory: 1024 * 1024 * 1024, // 1GB
            fuel_consumption: true,
            epoch_interruption: true,
            cache_dir: None,
        }
    }
}

impl WasmtimeRuntime {
    pub fn new(config: WasmtimeConfig) -> Result<Self> {
        let mut engine_config = wasmtime::Config::new();
        
        engine_config.wasm_component_model(config.enable_component_model);
        engine_config.wasm_multi_memory(true);
        engine_config.wasm_memory64(true);
        engine_config.wasm_threads(true);
        engine_config.wasm_simd(true);
        engine_config.wasm_relaxed_simd(true);
        engine_config.wasm_bulk_memory(true);
        engine_config.wasm_reference_types(true);
        engine_config.wasm_function_references(true);
        engine_config.wasm_gc(true);
        
        if config.fuel_consumption {
            engine_config.consume_fuel(true);
        }
        
        if config.epoch_interruption {
            engine_config.epoch_interruption(true);
        }
        
        if let Some(cache_dir) = &config.cache_dir {
            engine_config.cache_config_load(cache_dir)?;
        }
        
        // Resource limits
        engine_config.max_wasm_stack(config.max_wasm_stack);
        
        let engine = Engine::new(&engine_config)?;
        
        Ok(Self { engine, config })
    }

    /// Run a WASM module
    pub async fn run_module(&self, module_path: &PathBuf, args: &[String], env: &[(String, String)]) -> Result<RunResult> {
        info!("Running WASM module: {}", module_path.display());

        let module = Module::from_file(&self.engine, module_path)?;
        let mut store = Store::new(&self.engine, ());

        if self.config.fuel_consumption {
            store.add_fuel(1_000_000_000)?; // 1B fuel units
        }

        let mut linker = Linker::new(&self.engine);
        
        if self.config.enable_wasi {
            wasmtime_wasi::add_to_linker(&mut linker, |_| &mut ())?;
        }

        let instance = linker.instantiate(&mut store, &module)?;

        // Get entry point
        let start_func = instance.get_typed_func::<(), ()>(&mut store, "_start")?;
        
        // Run
        let result = start_func.call(&mut store, ());
        
        Ok(RunResult {
            success: result.is_ok(),
            error: result.err().map(|e| e.to_string()),
            fuel_consumed: if self.config.fuel_consumption { 
                Some(store.fuel_consumed().unwrap_or(0)) 
            } else { None },
        })
    }

    /// Run a WASM component
    pub async fn run_component(&self, component_path: &PathBuf, args: &[String]) -> Result<ComponentRunResult> {
        info!("Running WASM component: {}", component_path.display());

        // Component model execution
        let component = wasmtime::component::Component::from_file(&self.engine, component_path)?;
        
        let mut store = Store::new(&self.engine, ());
        let mut linker = wasmtime::component::Linker::new(&self.engine);
        
        if self.config.enable_wasi {
            wasmtime_wasi::add_to_linker(&mut linker, |_| &mut ())?;
        }

        let instance = linker.instantiate(&mut store, &component)?;

        // Find and call entry point
        let result = instance.get_export(&mut store, "run")
            .and_then(|e| e.func(&mut store))
            .and_then(|f| f.call(&mut store, &[]));

        Ok(ComponentRunResult {
            success: result.is_ok(),
            error: result.err().map(|e| e.to_string()),
        })
    }

    /// Create wasmtime-based container spec for runc
    pub fn create_container_spec(&self, module_path: &PathBuf, args: &[String]) -> oci_spec::runtime::Spec {
        let mut spec = oci_spec::runtime::Spec::default();
        
        spec.process = Some(oci_spec::runtime::Process {
            args: Some(vec!["wasmtime".to_string()].into_iter().chain(args.iter().cloned()).collect()),
            env: Some(vec![
                "WASMTIME_BACKTRACE_DETAILS=1".to_string(),
            ]),
            cwd: Some("/".to_string()),
            ..Default::default()
        });

        spec.root = Some(oci_spec::runtime::Root {
            path: "/".to_string(),
            readonly: Some(true),
        });

        spec.mounts = Some(vec![
            oci_spec::runtime::Mount {
                destination: "/module.wasm".to_string(),
                typ: "bind".to_string(),
                source: module_path.to_string_lossy().to_string(),
                options: Some(vec!["ro".to_string(), "bind".to_string()]),
            },
        ]);

        spec
    }

    /// Generate runit service for wasmtime
    pub fn generate_runit_service(&self, name: &str, module_path: &PathBuf) -> runit_integration::RunitService {
        runit_integration::create_wasmtime_service(name, module_path, &self.config)
    }
}

/// Run result
#[derive(Debug, Clone)]
pub struct RunResult {
    pub success: bool,
    pub error: Option<String>,
    pub fuel_consumed: Option<u64>,
}

/// Component run result
#[derive(Debug, Clone)]
pub struct ComponentRunResult {
    pub success: bool,
    pub error: Option<String>,
}

/// WASM module info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ModuleInfo {
    pub path: PathBuf,
    pub imports: Vec<ImportInfo>,
    pub exports: Vec<ExportInfo>,
    pub memory: Option<MemoryInfo>,
    pub component_model: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ImportInfo {
    pub module: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExportInfo {
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MemoryInfo {
    pub min: u64,
    pub max: Option<u64>,
    pub shared: bool,
}

/// Inspect WASM module
pub fn inspect_module(module_path: &PathBuf) -> Result<ModuleInfo> {
    let engine = Engine::default();
    let module = Module::from_file(&engine, module_path)?;
    
    let mut imports = Vec::new();
    let mut exports = Vec::new();
    
    for import in module.imports() {
        imports.push(ImportInfo {
            module: import.module().to_string(),
            name: import.name().to_string(),
            kind: format!("{:?}", import.ty()),
        });
    }
    
    for export in module.exports() {
        exports.push(ExportInfo {
            name: export.name().to_string(),
            kind: format!("{:?}", export.ty()),
        });
    }
    
    let memory = module.memory().map(|m| MemoryInfo {
        min: m.minimum(),
        max: m.maximum(),
        shared: m.shared(),
    });
    
    Ok(ModuleInfo {
        path: module_path.clone(),
        imports,
        exports,
        memory,
        component_model: false, // Would check for component model
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runtime_creation() {
        let config = WasmtimeConfig::default();
        let runtime = WasmtimeRuntime::new(config).unwrap();
        assert!(runtime.config.enable_wasi);
    }

    #[test]
    fn test_inspect_module() {
        // Would test with a real WASM file
    }
}