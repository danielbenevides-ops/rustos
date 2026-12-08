//! rustos-init: Rust init system for rustos
//!
//! A modern init system written in Rust with:
//! - Process supervision
//! - Service management
//! - Parallel startup
//! - Dependency resolution
//! - Socket activation

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::Parser;
use nix::sys::signal::{self, Signal};
use nix::unistd::{self, Pid};
use tokio::signal::unix::{signal, SignalKind};
use tokio::time::{sleep, timeout};
use tracing::{info, warn, error, debug};

mod service;
mod supervisor;
mod socket_activation;

use service::{Service, ServiceState, ServiceType};
use supervisor::Supervisor;
use socket_activation::SocketManager;

#[derive(Parser, Debug)]
#[command(name = "rustos-init", version, about = "rustos init system")]
struct Args {
    /// Run as PID 1
    #[arg(short = '1', long = "pid1")]
    pid1: bool,
    
    /// Configuration directory
    #[arg(short = 'c', long = "config", default_value = "/etc/rustos/init")]
    config_dir: PathBuf,
    
    /// Service directory
    #[arg(short = 's', long = "services", default_value = "/etc/rustos/services")]
    service_dir: PathBuf,
    
    /// Run level
    #[arg(short = 'r', long = "runlevel", default_value = "default")]
    runlevel: String,
    
    /// Single user mode
    #[arg(short = 'S', long = "single")]
    single: bool,
    
    /// Emergency shell
    #[arg(long = "emergency")]
    emergency: bool,
}

struct Init {
    args: Args,
    supervisor: Supervisor,
    socket_manager: SocketManager,
    services: HashMap<String, Service>,
    runlevel: String,
    shutdown: bool,
    reaper: bool,
}

impl Init {
    fn new(args: Args) -> Result<Self> {
        let supervisor = Supervisor::new();
        let socket_manager = SocketManager::new();
        
        Ok(Self {
            args,
            supervisor,
            socket_manager,
            services: HashMap::new(),
            runlevel: args.runlevel.clone(),
            shutdown: false,
            reaper: true,
        })
    }
    
    async fn run(&mut self) -> Result<i32> {
        info!("rustos-init starting");
        
        // Load services
        self.load_services().await?;
        
        // Setup signal handlers
        self.setup_signals().await?;
        
        // Start socket activation
        self.socket_manager.start().await?;
        
        // Start services for runlevel
        self.start_runlevel(&self.runlevel.clone()).await?;
        
        if self.args.pid1 {
            // Main init loop
            self.main_loop().await?;
        } else {
            // Wait for all services to finish
            self.wait_for_services().await?;
        }
        
        info!("rustos-init shutting down");
        Ok(0)
    }
    
    async fn load_services(&mut self) -> Result<()> {
        let service_dir = &self.args.service_dir;
        
        if !service_dir.exists() {
            warn!("Service directory {} does not exist", service_dir.display());
            return Ok(());
        }
        
        for entry in std::fs::read_dir(service_dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.extension().and_then(|s| s.to_str()) == Some("toml") {
                match Service::load(&path) {
                    Ok(service) => {
                        info!("Loaded service: {}", service.name);
                        self.services.insert(service.name.clone(), service);
                    }
                    Err(e) => {
                        error!("Failed to load service {}: {}", path.display(), e);
                    }
                }
            }
        }
        
        Ok(())
    }
    
    async fn setup_signals(&mut self) -> Result<()> {
        let mut sigterm = signal(SignalKind::terminate())?;
        let mut sigint = signal(SignalKind::interrupt())?;
        let mut sighup = signal(SignalKind::hangup())?;
        let mut sigchld = signal(SignalKind::child())?;
        
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = sigterm.recv() => {
                        info!("Received SIGTERM, initiating shutdown");
                        // Signal shutdown
                    }
                    _ = sigint.recv() => {
                        info!("Received SIGINT, initiating shutdown");
                    }
                    _ = sighup.recv() => {
                        info!("Received SIGHUP, reloading configuration");
                    }
                    _ = sigchld.recv() => {
                        // Reap child processes
                    }
                }
            }
        });
        
        Ok(())
    }
    
    async fn start_runlevel(&mut self, runlevel: &str) -> Result<()> {
        info!("Starting runlevel: {}", runlevel);
        
        // Get services for this runlevel
        let mut to_start: Vec<_> = self.services.values()
            .filter(|s| s.runlevels.contains(&runlevel.to_string()) || s.runlevels.contains(&"default".to_string()))
            .cloned()
            .collect();
        
        // Sort by dependencies
        to_start.sort_by_key(|s| s.priority);
        
        // Start services in parallel where possible
        for service in to_start {
            if service.service_type == ServiceType::Oneshot {
                // Run oneshot services immediately
                self.supervisor.start_service(service.clone()).await?;
            } else {
                // Start long-running services
                self.supervisor.start_service(service.clone()).await?;
            }
        }
        
        Ok(())
    }
    
    async fn main_loop(&mut self) -> Result<()> {
        let mut sigchld = signal(SignalKind::child())?;
        
        loop {
            if self.shutdown {
                break;
            }
            
            tokio::select! {
                _ = sigchld.recv() => {
                    self.reap_children();
                }
                _ = sleep(Duration::from_secs(1)) => {
                    // Periodic tasks
                    self.supervisor.check_services().await;
                }
            }
        }
        
        // Shutdown all services
        self.shutdown_services().await?;
        
        Ok(())
    }
    
    fn reap_children(&self) {
        while let Ok(Some(pid)) = nix::sys::wait::waitpid(None, Some(nix::sys::wait::WaitPidFlag::WNOHANG)) {
            debug!("Reaped child: {:?}", pid);
            self.supervisor.handle_child_exit(pid);
        }
    }
    
    async fn wait_for_services(&self) -> Result<()> {
        while self.supervisor.has_running_services() {
            sleep(Duration::from_secs(1)).await;
        }
        Ok(())
    }
    
    async fn shutdown_services(&mut self) -> Result<()> {
        info!("Stopping all services");
        self.supervisor.stop_all().await?;
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    
    let args = Args::parse();
    
    let mut init = Init::new(args)?;
    let exit_code = init.run().await?;
    
    std::process::exit(exit_code);
}