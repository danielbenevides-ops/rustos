//! Activation manager

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, RwLock};
use tokio::time::interval;
use tracing::{debug, error, info, warn};
use runit_core::{Error, Result, Service, ControlCommand};
use crate::listener::{SocketListener, AcceptedSocket, ActivationEnvironment};

/// Activation configuration
#[derive(Debug, Clone)]
pub struct ActivationConfig {
    /// Socket directory
    pub socket_dir: PathBuf,
    /// Max concurrent activations
    pub max_concurrent: usize,
    /// Activation timeout
    pub activation_timeout: Duration,
    /// Idle timeout (close listener after inactivity)
    pub idle_timeout: Option<Duration>,
    /// Restart on activation failure
    pub restart_on_failure: bool,
}

impl Default for ActivationConfig {
    fn default() -> Self {
        Self {
            socket_dir: PathBuf::from("/run/runit/sockets"),
            max_concurrent: 100,
            activation_timeout: Duration::from_secs(30),
            idle_timeout: Some(Duration::from_secs(300)),
            restart_on_failure: true,
        }
    }
}

/// Activation manager
pub struct ActivationManager {
    config: ActivationConfig,
    listeners: Arc<RwLock<HashMap<String, Arc<SocketListener>>>>,
    service_senders: Arc<RwLock<HashMap<String, mpsc::Sender<ActivationRequest>>>>,
    running: Arc<RwLock<bool>>,
    shutdown_tx: Option<mpsc::Sender<()>>,
}

/// Activation request
#[derive(Debug)]
pub struct ActivationRequest {
    pub socket: AcceptedSocket,
    pub response_tx: mpsc::Sender<ActivationResponse>,
}

/// Activation response
#[derive(Debug)]
pub struct ActivationResponse {
    pub success: bool,
    pub error: Option<String>,
    pub pid: Option<u32>,
}

impl ActivationManager {
    /// Create a new activation manager
    pub fn new(socket_dir: PathBuf) -> Result<Self> {
        Ok(Self {
            config: ActivationConfig {
                socket_dir,
                ..Default::default()
            },
            listeners: Arc::new(RwLock::new(HashMap::new())),
            service_senders: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(false)),
            shutdown_tx: None,
        })
    }

    /// Add a listener
    pub async fn add_listener(&self, service: String, listener: Arc<SocketListener>) -> Result<()> {
        let mut listeners = self.listeners.write().await;
        listeners.insert(service, listener);
        Ok(())
    }

    /// Remove a listener
    pub async fn remove_listener(&self, service: &str) -> Result<()> {
        let mut listeners = self.listeners.write().await;
        if let Some(listener) = listeners.remove(service) {
            listener.close().await?;
        }
        self.service_senders.write().await.remove(service);
        Ok(())
    }

    /// Register service control channel
    pub async fn register_service(&self, service: String, sender: mpsc::Sender<ActivationRequest>) {
        self.service_senders.write().await.insert(service, sender);
    }

    /// Start the activation manager
    pub async fn start(&self) -> Result<()> {
        let mut running = self.running.write().await;
        if *running {
            return Ok(());
        }
        *running = true;

        let (shutdown_tx, mut shutdown_rx) = mpsc::channel(1);
        self.shutdown_tx = Some(shutdown_tx);

        // Start accept loops for each listener
        let listeners = self.listeners.clone();
        let service_senders = self.service_senders.clone();
        let config = self.config.clone();
        let running = self.running.clone();

        tokio::spawn(async move {
            info!("Activation manager started");
            
            let mut idle_interval = interval(Duration::from_secs(60));
            
            loop {
                tokio::select! {
                    _ = idle_interval.tick() => {
                        if !*running.read().await {
                            break;
                        }
                        // Check for idle listeners
                        if let Some(timeout) = config.idle_timeout {
                            Self::check_idle(&listeners, timeout).await;
                        }
                    }
                    _ = shutdown_rx.recv() => {
                        break;
                    }
                }
            }
            
            info!("Activation manager stopped");
        });

        // Start accept loops for each listener
        self.start_accept_loops().await?;

        Ok(())
    }

    /// Start accept loops for all listeners
    async fn start_accept_loops(&self) -> Result<()> {
        let listeners = self.listeners.read().await;
        
        for (service, listener) in listeners.iter() {
            let service = service.clone();
            let listener = listener.clone();
            let service_senders = self.service_senders.clone();
            let config = self.config.clone();

            tokio::spawn(async move {
                Self::accept_loop(service, listener, service_senders, config).await;
            });
        }

        Ok(())
    }

    /// Accept loop for a listener
    async fn accept_loop(
        service: String,
        listener: Arc<SocketListener>,
        service_senders: Arc<RwLock<HashMap<String, mpsc::Sender<ActivationRequest>>>>,
        config: ActivationConfig,
    ) {
        info!("Starting accept loop for {}", service);

        loop {
            let socket = match listener.accept().await {
                Ok(socket) => socket,
                Err(e) => {
                    error!("Accept error for {}: {}", service, e);
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            };

            debug!("Accepted connection for {}", service);

            // Get service sender
            let sender = {
                let senders = service_senders.read().await;
                senders.get(&service).cloned()
            };

            if let Some(sender) = sender {
                let (response_tx, response_rx) = mpsc::channel(1);
                
                let request = ActivationRequest {
                    socket,
                    response_tx,
                };

                if sender.send(request).await.is_err() {
                    error!("Failed to send activation request for {}", service);
                } else {
                    // Wait for response with timeout
                    match tokio::time::timeout(config.activation_timeout, response_rx.recv()).await {
                        Ok(Some(response)) => {
                            if !response.success {
                                warn!("Activation failed for {}: {:?}", service, response.error);
                            } else {
                                debug!("Activation succeeded for {} (pid: {:?})", service, response.pid);
                            }
                        }
                        Ok(None) => {
                            warn!("Activation response channel closed for {}", service);
                        }
                        Err(_) => {
                            warn!("Activation timeout for {}", service);
                        }
                    }
                }
            } else {
                warn!("No service handler for {}", service);
            }
        }
    }

    /// Check for idle listeners
    async fn check_idle(listeners: &Arc<RwLock<HashMap<String, Arc<SocketListener>>>>, timeout: Duration) {
        // Would track last activity time per listener
        // For now, just a placeholder
    }

    /// Stop the activation manager
    pub async fn stop(&self) -> Result<()> {
        if let Some(tx) = &self.shutdown_tx {
            let _ = tx.send(()).await;
        }
        
        let mut running = self.running.write().await;
        *running = false;

        // Close all listeners
        let mut listeners = self.listeners.write().await;
        for (_, listener) in listeners.drain() {
            let _ = listener.close().await;
        }

        Ok(())
    }

    /// Get listener for service
    pub async fn get_listener(&self, service: &str) -> Option<Arc<SocketListener>> {
        self.listeners.read().await.get(service).cloned()
    }

    /// List all listeners
    pub async fn list_listeners(&self) -> Vec<String> {
        self.listeners.read().await.keys().cloned().collect()
    }

    /// Activate service with inherited FDs (systemd-style)
    pub async fn activate_with_fds(
        &self,
        service: &str,
        env: ActivationEnvironment,
    ) -> Result<ActivationResponse> {
        let sender = {
            let senders = self.service_senders.read().await;
            senders.get(service).cloned()
        };

        if let Some(sender) = sender {
            // Create a pseudo-socket from inherited FDs
            // This is a simplified version - real implementation would pass FDs to service
            let (response_tx, response_rx) = mpsc::channel(1);
            
            let request = ActivationRequest {
                socket: AcceptedSocket::Tcp(
                    // Can't create real socket from FD easily in this context
                    tokio::net::TcpStream::connect("127.0.0.1:0").await?,
                    "127.0.0.1:0".parse().unwrap(),
                ),
                response_tx,
            };

            sender.send(request).await
                .map_err(|_| Error::Other("Failed to send activation request".to_string()))?;

            response_rx.recv().await
                .ok_or_else(|| Error::Other("No response from service".to_string()))
        } else {
            Err(Error::ServiceNotFound(service.to_string()))
        }
    }
}

/// Service-side activation handler
pub struct ServiceActivator {
    service_name: String,
    request_rx: mpsc::Receiver<ActivationRequest>,
    control_tx: mpsc::Sender<ControlCommand>,
}

impl ServiceActivator {
    /// Create a new service activator
    pub fn new(service_name: String) -> (Self, mpsc::Sender<ActivationRequest>) {
        let (request_tx, request_rx) = mpsc::channel(100);
        let (control_tx, _) = mpsc::channel(100); // Would connect to supervisor
        
        (Self {
            service_name,
            request_rx,
            control_tx,
        }, request_tx)
    }

    /// Run the activator
    pub async fn run(mut self) -> Result<()> {
        while let Some(request) = self.request_rx.recv().await {
            let response = self.handle_activation(request.socket).await;
            let _ = request.response_tx.send(response).await;
        }
        Ok(())
    }

    /// Handle an activation request
    async fn handle_activation(&self, socket: AcceptedSocket) -> ActivationResponse {
        // Start the service with the socket
        // This would integrate with the supervisor
        match self.control_tx.send(ControlCommand::Start).await {
            Ok(_) => ActivationResponse {
                success: true,
                error: None,
                pid: None, // Would get from supervisor
            },
            Err(e) => ActivationResponse {
                success: false,
                error: Some(e.to_string()),
                pid: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_activation_manager() {
        let dir = tempdir().unwrap();
        let manager = ActivationManager::new(dir.path().to_path_buf()).unwrap();
        
        assert!(!manager.list_listeners().await.is_empty() == false);
    }
}