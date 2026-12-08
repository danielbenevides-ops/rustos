//! Template engine using Tera

use std::path::PathBuf;
use std::collections::HashMap;
use tera::{Tera, Context};
use runit_core::{Error, Result, Service};
use serde_json::Value;
use tracing::{debug, error};

/// Template engine configuration
#[derive(Debug, Clone)]
pub struct TemplateConfig {
    /// Template directory
    pub template_dir: PathBuf,
    /// Template file extension
    pub extension: String,
    /// Auto-escape
    pub autoescape: bool,
    /// Template cache
    pub cache: bool,
}

impl Default for TemplateConfig {
    fn default() -> Self {
        Self {
            template_dir: PathBuf::from("/etc/runit/templates"),
            extension: ".tmpl".to_string(),
            autoescape: false,
            cache: true,
        }
    }
}

/// Template rendering context
#[derive(Debug, Clone)]
pub struct TemplateContext {
    /// Instance name
    pub instance: String,
    /// Template parameters
    pub params: Value,
    /// Service defaults
    pub defaults: HashMap<String, Value>,
    /// Environment variables
    pub env: HashMap<String, String>,
}

impl TemplateContext {
    /// Create a new context
    pub fn new(instance: String, params: Value) -> Self {
        Self {
            instance,
            params,
            defaults: HashMap::new(),
            env: std::env::vars().collect(),
        }
    }

    /// Add a default value
    pub fn with_default(mut self, key: String, value: Value) -> Self {
        self.defaults.insert(key, value);
        self
    }

    /// Convert to Tera context
    pub fn to_tera(&self) -> Context {
        let mut ctx = Context::new();
        ctx.insert("instance", &self.instance);
        ctx.insert("params", &self.params);
        ctx.insert("defaults", &self.defaults);
        ctx.insert("env", &self.env);
        ctx
    }
}

/// Template engine
pub struct TemplateEngine {
    tera: Tera,
    config: TemplateConfig,
}

impl TemplateEngine {
    /// Create a new template engine
    pub fn new(template_dir: PathBuf) -> Result<Self> {
        let config = TemplateConfig {
            template_dir: template_dir.clone(),
            ..Default::default()
        };

        let pattern = format!("{}/**/*{}", template_dir.display(), config.extension);
        let tera = Tera::new(&pattern)
            .map_err(|e| Error::Other(format!("Failed to create template engine: {}", e)))?;

        Ok(Self { tera, config })
    }

    /// Render a template
    pub fn render(&self, template: &str, context: &TemplateContext) -> Result<String> {
        self.tera.render(template, &context.to_tera())
            .map_err(|e| Error::Other(format!("Template render error: {}", e)))
    }

    /// Render a template to a service
    pub fn render_service(&self, template: &str, context: &TemplateContext) -> Result<Service> {
        let rendered = self.render(template, context)?;
        let service: Service = serde_json::from_str(&rendered)
            .map_err(|e| Error::Other(format!("Failed to parse rendered service: {}", e)))?;
        Ok(service)
    }

    /// Get template names
    pub fn templates(&self) -> Vec<String> {
        self.tera.get_template_names().map(|s| s.to_string()).collect()
    }

    /// Check if template exists
    pub fn has_template(&self, name: &str) -> bool {
        self.tera.get_template(name).is_ok()
    }

    /// Add a template from string
    pub fn add_template(&mut self, name: &str, content: &str) -> Result<()> {
        self.tera.add_raw_template(name, content)
            .map_err(|e| Error::Other(format!("Failed to add template: {}", e)))?;
        Ok(())
    }

    /// Reload templates
    pub fn reload(&mut self) -> Result<()> {
        let pattern = format!("{}/**/*{}", self.config.template_dir.display(), self.config.extension);
        self.tera.full_reload()
            .map_err(|e| Error::Other(format!("Failed to reload templates: {}", e)))?;
        Ok(())
    }
}

/// Built-in template functions
pub mod functions {
    use tera::Function;
    use std::collections::HashMap;
    use serde_json::Value;

    /// to_uppercase function
    pub struct ToUppercase;
    impl Function for ToUppercase {
        fn call(&self, args: &HashMap<String, Value>) -> Result<Value, tera::Error> {
            let value = args.get("value").ok_or("Missing value")?;
            Ok(Value::String(value.as_str().unwrap_or("").to_uppercase()))
        }
    }

    /// to_lowercase function
    pub struct ToLowercase;
    impl Function for ToLowercase {
        fn call(&self, args: &HashMap<String, Value>) -> Result<Value, tera::Error> {
            let value = args.get("value").ok_or("Missing value")?;
            Ok(Value::String(value.as_str().unwrap_or("").to_lowercase()))
        }
    }

    /// default function
    pub struct DefaultFn;
    impl Function for DefaultFn {
        fn call(&self, args: &HashMap<String, Value>) -> Result<Value, tera::Error> {
            let value = args.get("value");
            let default = args.get("default").unwrap_or(&Value::Null);
            Ok(value.cloned().unwrap_or(default.clone()))
        }
    }

    /// env function
    pub struct EnvFn;
    impl Function for EnvFn {
        fn call(&self, args: &HashMap<String, Value>) -> Result<Value, tera::Error> {
            let key = args.get("key").ok_or("Missing key")?.as_str().unwrap_or("");
            let default = args.get("default");
            Ok(std::env::var(key).ok().map(Value::String).unwrap_or(default.cloned().unwrap_or(Value::Null)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_template_engine() {
        let dir = tempdir().unwrap();
        let template_dir = dir.path().join("templates");
        std::fs::create_dir_all(&template_dir).unwrap();
        
        std::fs::write(
            template_dir.join("test.tmpl"),
            r#"{"name": "{{ instance }}", "command": "echo {{ params.message }}", "args": []}"#
        ).unwrap();

        let engine = TemplateEngine::new(template_dir).unwrap();
        
        let context = TemplateContext::new(
            "test-instance".to_string(),
            serde_json::json!({"message": "hello"})
        );

        let result = engine.render("test.tmpl", &context).unwrap();
        assert!(result.contains("test-instance"));
        assert!(result.contains("hello"));
    }
}