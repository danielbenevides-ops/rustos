//! WASM Component Model support

use anyhow::Result;
use std::path::PathBuf;
use wasmtime::component::{Component, Linker, Instance, ComponentType};
use wasmtime::{Engine, Store};
use wasmtime_wasi::preview2;
use crate::WasmtimeConfig;

/// Component instance
pub struct ComponentInstance {
    pub store: Store<preview2::WasiCtx>,
    pub instance: Instance,
    pub component: Component,
}

impl ComponentInstance {
    /// Create new component instance
    pub fn new(engine: &Engine, component_path: &PathBuf, config: &WasmtimeConfig) -> Result<Self> {
        let component = Component::from_file(engine, component_path)?;
        
        let mut linker = Linker::new(engine);
        
        // Build WASI P2 context
        let wasi_ctx = preview2::WasiCtxBuilder::new()
            .inherit_stdio()
            .build();
        
        let mut store = Store::new(engine, wasi_ctx);
        
        // Add WASI P2 to linker
        preview2::add_to_linker(&mut linker, |ctx: &mut preview2::WasiCtx| ctx)?;
        
        let instance = linker.instantiate(&mut store, &component)?;
        
        Ok(Self { store, instance, component })
    }

    /// Get export by name
    pub fn get_export(&mut self, name: &str) -> Option<wasmtime::component::Func> {
        self.instance.get_export(&mut self.store, name).and_then(|e| e.func())
    }

    /// Call function
    pub fn call(&mut self, name: &str, args: &[wasmtime::Val]) -> Result<Vec<wasmtime::Val>> {
        let func = self.get_export(name).ok_or_else(|| anyhow::anyhow!("Export not found: {}", name))?;
        let results = func.call(&mut self.store, args)?;
        Ok(results)
    }

    /// Get component interface
    pub fn get_interface(&self) -> ComponentInterface {
        ComponentInterface::from_component(&self.component)
    }
}

/// Component interface description
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ComponentInterface {
    pub imports: Vec<InterfaceImport>,
    pub exports: Vec<InterfaceExport>,
    pub types: Vec<InterfaceType>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InterfaceImport {
    pub name: String,
    pub interface: String,
    pub functions: Vec<FunctionSig>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InterfaceExport {
    pub name: String,
    pub interface: String,
    pub functions: Vec<FunctionSig>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FunctionSig {
    pub name: String,
    pub params: Vec<Param>,
    pub results: Vec<Param>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Param {
    pub name: String,
    pub type_: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InterfaceType {
    pub name: String,
    pub kind: String,
    pub definition: serde_json::Value,
}

impl ComponentInterface {
    fn from_component(component: &Component) -> Self {
        // Would extract interface from component
        Self {
            imports: vec![],
            exports: vec![],
            types: vec![],
        }
    }
}

/// Compose multiple components
pub fn compose_components(
    engine: &Engine,
    components: &[PathBuf],
    config: &WasmtimeConfig,
) -> Result<ComponentInstance> {
    // Would use wasmtime component composition
    let first = &components[0];
    ComponentInstance::new(engine, first, config)
}

/// Component adapter for wasi preview 1
pub mod adapter {
    use super::*;
    
    /// Create adapter for wasi preview 1
    pub fn create_wasi_p1_adapter(engine: &Engine) -> Result<Component> {
        // Would create adapter component
        Err(anyhow::anyhow!("Not implemented"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_component_interface() {
        let interface = ComponentInterface {
            imports: vec![],
            exports: vec![],
            types: vec![],
        };
        assert!(interface.imports.is_empty());
    }
}