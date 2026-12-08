//! RustOS Telegraf - Pure Rust Telegraf-compatible metrics collection agent
//! Plugin-based: input, processor, aggregator, output plugins

mod config;
mod plugin;
mod metric;
mod input;
mod processor;
mod aggregator;
mod output;
mod runit;

pub use config::{TelegrafConfig, AgentConfig, InputConfig, ProcessorConfig, AggregatorConfig, OutputConfig};
pub use plugin::{Plugin, PluginType, PluginContext};
pub use metric::{Metric, Field, Tag, Timestamp, MetricType};
pub use input::{InputPlugin, SystemInput, CpuInput, MemInput, DiskInput, NetInput, ProcessInput, 
                 DockerInput, KubernetesInput, HttpInput, MqttInput, KafkaInput, SqlInput, RedisInput};
pub use processor::{ProcessorPlugin, RegexProcessor, EnumProcessor, ConverterProcessor, 
                     OverrideProcessor, PrinterProcessor, StarlarkProcessor};
pub use aggregator::{AggregatorPlugin, BasicAggregator, CounterAggregator, MinMaxAggregator};
pub use output::{OutputPlugin, InfluxDBOutput, PrometheusOutput, HttpOutput, FileOutput, 
                  KafkaOutput, MqttOutput, AmqpOutput, SqlOutput, CloudWatchOutput};
pub use error::{TelegrafError, Result};
pub use runit::{TelegrafRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main Telegraf service manager
pub struct TelegrafService {
    config: Arc<RwLock<TelegrafConfig>>,
    inputs: Arc<tokio::sync::RwLock<Vec<Box<dyn InputPlugin + Send + Sync>>>>,
    processors: Arc<tokio::sync::RwLock<Vec<Box<dyn ProcessorPlugin + Send + Sync>>>>,
    aggregators: Arc<tokio::sync::RwLock<Vec<Box<dyn AggregatorPlugin + Send + Sync>>>>,
    outputs: Arc<tokio::sync::RwLock<Vec<Box<dyn OutputPlugin + Send + Sync>>>>,
}

impl TelegrafService {
    pub fn new(config: TelegrafConfig) -> Result<Self> {
        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            inputs: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            processors: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            aggregators: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            outputs: Arc::new(tokio::sync::RwLock::new(Vec::new())),
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting Telegraf service");
        
        let config = self.config.read().await.clone();
        
        // Load input plugins
        self.load_inputs(&config).await?;
        
        // Load processor plugins
        self.load_processors(&config).await?;
        
        // Load aggregator plugins
        self.load_aggregators(&config).await?;
        
        // Load output plugins
        self.load_outputs(&config).await?;

        // Start all plugins
        for input in self.inputs.write().await.iter_mut() {
            input.start().await?;
        }
        
        for processor in self.processors.write().await.iter_mut() {
            processor.start().await?;
        }
        
        for aggregator in self.aggregators.write().await.iter_mut() {
            aggregator.start().await?;
        }
        
        for output in self.outputs.write().await.iter_mut() {
            output.start().await?;
        }

        info!("Telegraf service started: {} inputs, {} processors, {} aggregators, {} outputs",
              self.inputs.read().await.len(),
              self.processors.read().await.len(),
              self.aggregators.read().await.len(),
              self.outputs.read().await.len());
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping Telegraf service");
        
        for input in self.inputs.write().await.iter_mut() {
            input.stop().await?;
        }
        
        for processor in self.processors.write().await.iter_mut() {
            processor.stop().await?;
        }
        
        for aggregator in self.aggregators.write().await.iter_mut() {
            aggregator.stop().await?;
        }
        
        for output in self.outputs.write().await.iter_mut() {
            output.stop().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading Telegraf configuration");
        
        self.stop().await?;
        
        self.inputs.write().await.clear();
        self.processors.write().await.clear();
        self.aggregators.write().await.clear();
        self.outputs.write().await.clear();
        
        let config = self.config.read().await.clone();
        self.load_inputs(&config).await?;
        self.load_processors(&config).await?;
        self.load_aggregators(&config).await?;
        self.load_outputs(&config).await?;
        
        // Restart all
        self.start().await?;

        Ok(())
    }

    async fn load_inputs(&mut self, config: &TelegrafConfig) -> Result<()> {
        let mut inputs = self.inputs.write().await;
        
        for (name, input_config) in &config.inputs {
            match name.as_str() {
                "cpu" => inputs.push(Box::new(CpuInput::new(input_config.clone())?)),
                "mem" => inputs.push(Box::new(MemInput::new(input_config.clone())?)),
                "disk" => inputs.push(Box::new(DiskInput::new(input_config.clone())?)),
                "net" => inputs.push(Box::new(NetInput::new(input_config.clone())?)),
                "processes" => inputs.push(Box::new(ProcessInput::new(input_config.clone())?)),
                "docker" => inputs.push(Box::new(DockerInput::new(input_config.clone())?)),
                "kubernetes" => inputs.push(Box::new(KubernetesInput::new(input_config.clone())?)),
                "http" => inputs.push(Box::new(HttpInput::new(input_config.clone())?)),
                "mqtt_consumer" => inputs.push(Box::new(MqttInput::new(input_config.clone())?)),
                "kafka_consumer" => inputs.push(Box::new(KafkaInput::new(input_config.clone())?)),
                "sql" => inputs.push(Box::new(SqlInput::new(input_config.clone())?)),
                "redis" => inputs.push(Box::new(RedisInput::new(input_config.clone())?)),
                _ => warn!("Unknown input plugin: {}", name),
            }
        }
        Ok(())
    }

    async fn load_processors(&mut self, config: &TelegrafConfig) -> Result<()> {
        let mut processors = self.processors.write().await;
        
        for (name, proc_config) in &config.processors {
            match name.as_str() {
                "regex" => processors.push(Box::new(RegexProcessor::new(proc_config.clone())?)),
                "enum" => processors.push(Box::new(EnumProcessor::new(proc_config.clone())?)),
                "converter" => processors.push(Box::new(ConverterProcessor::new(proc_config.clone())?)),
                "override" => processors.push(Box::new(OverrideProcessor::new(proc_config.clone())?)),
                "printer" => processors.push(Box::new(PrinterProcessor::new(proc_config.clone())?)),
                "starlark" => processors.push(Box::new(StarlarkProcessor::new(proc_config.clone())?)),
                _ => warn!("Unknown processor plugin: {}", name),
            }
        }
        Ok(())
    }

    async fn load_aggregators(&mut self, config: &TelegrafConfig) -> Result<()> {
        let mut aggregators = self.aggregators.write().await;
        
        for (name, agg_config) in &config.aggregators {
            match name.as_str() {
                "basic" => aggregators.push(Box::new(BasicAggregator::new(agg_config.clone())?)),
                "counter" => aggregators.push(Box::new(CounterAggregator::new(agg_config.clone())?)),
                "minmax" => aggregators.push(Box::new(MinMaxAggregator::new(agg_config.clone())?)),
                _ => warn!("Unknown aggregator plugin: {}", name),
            }
        }
        Ok(())
    }

    async fn load_outputs(&mut self, config: &TelegrafConfig) -> Result<()> {
        let mut outputs = self.outputs.write().await;
        
        for (name, out_config) in &config.outputs {
            match name.as_str() {
                "influxdb" => outputs.push(Box::new(InfluxDBOutput::new(out_config.clone())?)),
                "prometheus" => outputs.push(Box::new(PrometheusOutput::new(out_config.clone())?)),
                "http" => outputs.push(Box::new(HttpOutput::new(out_config.clone())?)),
                "file" => outputs.push(Box::new(FileOutput::new(out_config.clone())?)),
                "kafka" => outputs.push(Box::new(KafkaOutput::new(out_config.clone())?)),
                "mqtt" => outputs.push(Box::new(MqttOutput::new(out_config.clone())?)),
                "amqp" => outputs.push(Box::new(AmqpOutput::new(out_config.clone())?)),
                "sql" => outputs.push(Box::new(SqlOutput::new(out_config.clone())?)),
                "cloudwatch" => outputs.push(Box::new(CloudWatchOutput::new(out_config.clone())?)),
                _ => warn!("Unknown output plugin: {}", name),
            }
        }
        Ok(())
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check inputs
        let inputs = self.inputs.read().await;
        let mut running_inputs = 0;
        for input in inputs.iter() {
            if input.is_running().await {
                running_inputs += 1;
            }
        }
        if running_inputs == inputs.len() && !inputs.is_empty() {
            status.add_check("inputs", true, &format!("{}/{} inputs running", running_inputs, inputs.len()));
        } else if inputs.is_empty() {
            status.add_check("inputs", false, "No input plugins loaded");
        } else {
            status.add_check("inputs", false, &format!("{}/{} inputs running", running_inputs, inputs.len()));
        }
        
        // Check outputs
        let outputs = self.outputs.read().await;
        let mut running_outputs = 0;
        for output in outputs.iter() {
            if output.is_running().await {
                running_outputs += 1;
            }
        }
        if running_outputs == outputs.len() && !outputs.is_empty() {
            status.add_check("outputs", true, &format!("{}/{} outputs running", running_outputs, outputs.len()));
        } else if outputs.is_empty() {
            status.add_check("outputs", false, "No output plugins loaded");
        } else {
            status.add_check("outputs", false, &format!("{}/{} outputs running", running_outputs, outputs.len()));
        }

        status
    }
}

/// Health status for runit supervision
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HealthStatus {
    pub healthy: bool,
    pub checks: Vec<HealthCheck>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HealthCheck {
    pub name: String,
    pub healthy: bool,
    pub message: String,
}

impl HealthStatus {
    pub fn healthy() -> Self {
        Self {
            healthy: true,
            checks: Vec::new(),
            timestamp: chrono::Utc::now(),
        }
    }

    pub fn add_check(&mut self, name: &str, healthy: bool, message: &str) {
        self.checks.push(HealthCheck {
            name: name.to_string(),
            healthy,
            message: message.to_string(),
        });
        if !healthy {
            self.healthy = false;
        }
    }
}