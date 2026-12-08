//! Signal handling for containers

use nix::sys::signal::{Signal, SigAction, SaFlags, SigHandler, SigSet};
use nix::unistd::Pid;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{debug, warn};

/// Signal forwarder for container processes
pub struct SignalForwarder {
    container_pid: Arc<Mutex<Option<Pid>>>,
    forward_signals: Vec<Signal>,
}

impl SignalForwarder {
    pub fn new() -> Self {
        Self {
            container_pid: Arc::new(Mutex::new(None)),
            forward_signals: vec![
                Signal::SIGTERM,
                Signal::SIGINT,
                Signal::SIGHUP,
                Signal::SIGQUIT,
                Signal::SIGUSR1,
                Signal::SIGUSR2,
            ],
        }
    }
    
    pub fn with_signals(mut self, signals: Vec<Signal>) -> Self {
        self.forward_signals = signals;
        self
    }
    
    pub async fn set_container_pid(&self, pid: Pid) {
        *self.container_pid.lock().await = Some(pid);
    }
    
    pub async fn clear_container_pid(&self) {
        *self.container_pid.lock().await = None;
    }
    
    /// Forward a signal to the container process
    pub async fn forward(&self, signal: Signal) -> nix::Result<()> {
        if let Some(pid) = *self.container_pid.lock().await {
            debug!("Forwarding signal {:?} to container PID {}", signal, pid);
            nix::sys::signal::kill(pid, signal)
        } else {
            warn!("No container PID set, cannot forward signal {:?}", signal);
            Ok(())
        }
    }
    
    /// Setup signal handlers for the runtime process
    pub fn setup_handlers(&self) -> nix::Result<()> {
        let forwarder = self.clone();
        
        for signal in &self.forward_signals {
            let action = SigAction::new(
                SigHandler::Handler(move |sig| {
                    // This runs in signal context - use async-safe operations only
                    // We'll use a channel to forward to async context
                    let _ = sig; // suppress unused warning
                }),
                SaFlags::SA_RESTART,
                SigSet::empty(),
            );
            
            unsafe {
                nix::sys::signal::sigaction(*signal, &action)?;
            }
        }
        
        Ok(())
    }
}

impl Clone for SignalForwarder {
    fn clone(&self) -> Self {
        Self {
            container_pid: self.container_pid.clone(),
            forward_signals: self.forward_signals.clone(),
        }
    }
}

/// Signal handling utilities
pub mod util {
    use super::*;
    
    /// Block all signals in current thread
    pub fn block_all_signals() -> nix::Result<SigSet> {
        let mut set = SigSet::empty();
        for sig in Signal::iterator() {
            set.add(sig);
        }
        nix::sys::signal::pthread_sigmask(nix::sys::signal::SigmaskHow::SIG_BLOCK, Some(&set), None)
    }
    
    /// Unblock all signals
    pub fn unblock_all_signals(old_set: &SigSet) -> nix::Result<()> {
        nix::sys::signal::pthread_sigmask(nix::sys::signal::SigmaskHow::SIG_SETMASK, Some(old_set), None)
    }
    
    /// Wait for a signal
    pub fn wait_signal(signals: &[Signal]) -> nix::Result<Signal> {
        let mut set = SigSet::empty();
        for sig in signals {
            set.add(*sig);
        }
        
        let mut siginfo = nix::sys::signal::siginfo_t::default();
        nix::sys::signal::sigtimedwait(&set, None, &mut siginfo)
            .map(|_| Signal::try_from(siginfo.si_signo).unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_signal_forwarder_creation() {
        let forwarder = SignalForwarder::new();
        assert_eq!(forwarder.forward_signals.len(), 6);
    }
    
    #[test]
    fn test_signal_iterator() {
        let signals: Vec<Signal> = Signal::iterator().collect();
        assert!(signals.contains(&Signal::SIGTERM));
        assert!(signals.contains(&Signal::SIGKILL));
    }
}