//! WASM runtime implementation

use anyhow::Result;
use std::path::PathBuf;
use wasmtime::{Engine, Store, Module, Instance, Linker, Config};
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder};
use crate::WasmtimeConfig;

/// WASM instance with WASI
pub struct WasmInstance {
    pub store: Store<WasiCtx>,
    pub instance: Instance,
    pub module: Module,
}

impl WasmInstance {
    /// Create new WASM instance
    pub fn new(engine: &Engine, module_path: &PathBuf, config: &WasmtimeConfig) -> Result<Self> {
        let module = Module::from_file(engine, module_path)?;
        
        let mut linker = Linker::new(engine);
        
        // Build WASI context
        let wasi_ctx = WasiCtxBuilder::new()
            .inherit_stdio()
            .inherit_args()?
            .build();
        
        let mut store = Store::new(engine, wasi_ctx);
        
        if config.fuel_consumption {
            store.add_fuel(1_000_000_000)?;
        }
        
        // Add WASI to linker
        wasmtime_wasi::add_to_linker(&mut linker, |ctx: &mut WasiCtx| ctx)?;
        
        let instance = linker.instantiate(&mut store, &module)?;
        
        Ok(Self { store, instance, module })
    }

    /// Call function by name
    pub fn call(&mut self, name: &str, args: &[wasmtime::Val]) -> Result<Vec<wasmtime::Val>> {
        let func = self.instance.get_typed_func(&mut self.store, name)?;
        let results = func.call(&mut self.store, args)?;
        Ok(results)
    }

    /// Get exported function
    pub fn get_export(&mut self, name: &str) -> Option<wasmtime::Func> {
        self.instance.get_export(&mut self.store, name).and_then(|e| e.func())
    }

    /// Get fuel consumed
    pub fn fuel_consumed(&self) -> Option<u64> {
        self.store.fuel_consumed().ok()
    }
}

/// Runtime pool for managing multiple instances
pub struct RuntimePool {
    engine: Engine,
    config: WasmtimeConfig,
    instances: Vec<WasmInstance>,
}

impl RuntimePool {
    pub fn new(config: WasmtimeConfig) -> Result<Self> {
        let mut engine_config = Config::new();
        engine_config.wasm_component_model(config.enable_component_model);
        engine_config.consume_fuel(config.fuel_consumption);
        
        let engine = Engine::new(&engine_config)?;
        
        Ok(Self {
            engine,
            config,
            instances: Vec::new(),
        })
    }

    /// Spawn new instance
    pub fn spawn(&mut self, module_path: &PathBuf) -> Result<usize> {
        let instance = WasmInstance::new(&self.engine, module_path, &self.config)?;
        self.instances.push(instance);
        Ok(self.instances.len() - 1)
    }

    /// Get instance by index
    pub fn get(&mut self, index: usize) -> Option<&mut WasmInstance> {
        self.instances.get_mut(index)
    }

    /// Remove instance
    pub fn remove(&mut self, index: usize) -> Option<WasmInstance> {
        if index < self.instances.len() {
            Some(self.instances.remove(index))
        } else {
            None
        }
    }
}

/// AOT compilation for WASM modules
pub fn compile_aot(module_path: &PathBuf, output_path: &PathBuf, config: &WasmtimeConfig) -> Result<()> {
    let mut engine_config = Config::new();
    engine_config.wasm_component_model(config.enable_component_model);
    let engine = Engine::new(&engine_config)?;
    
    let module = Module::from_file(&engine, module_path)?;
    let artifact = module.serialize()?;
    
    std::fs::write(output_path, artifact)?;
    
    Ok(())
}

/// Load AOT compiled module
pub fn load_aot(engine: &Engine, artifact_path: &PathBuf) -> Result<Module> {
    let artifact = std::fs::read(artifact_path)?;
    Module::deserialize(engine, &artifact)
}

/// WASI preview 2 (component model) support
pub mod wasi_p2 {
    use super::*;
    
    /// Create WASI P2 context
    pub fn create_wasi_p2_ctx() -> wasmtime_wasi::preview2::WasiCtx {
        wasmtime_wasi::preview2::WasiCtxBuilder::new()
            .inherit_stdio()
            .build()
    }
    
    /// Add WASI P2 to linker
    pub fn add_to_linker(linker: &mut wasmtime::component::Linker<()>) -> Result<()> {
        wasmtime_wasi::preview2::add_to_linker(linker, |_| &mut ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runtime_pool() {
        let config = WasmtimeConfig::default();
        let pool = RuntimePool::new(config).unwrap();
        assert!(pool.instances.is_empty());
    }
}