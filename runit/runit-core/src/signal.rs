//! Signal handling for runit

#[cfg(unix)]
use std::collections::HashMap;
#[cfg(unix)]
use std::sync::Arc;
#[cfg(unix)]
use tokio::sync::{mpsc, RwLock};
#[cfg(unix)]
use tokio::signal::unix::{signal, SignalKind, Signal};
#[cfg(unix)]
use nix::sys::signal::{Signal as NixSignal, SigAction, SaFlags, SigHandler, SigSet};
use tracing::{debug, error, info, warn};
use crate::{Error, Result};

/// Signal handler for runit
#[cfg(unix)]
pub struct SignalHandler {
    /// Signal receivers
    receivers: Arc<RwLock<HashMap<NixSignal, mpsc::Sender<()>>>>,
    /// Shutdown signal
    shutdown_tx: mpsc::Sender<()>,
    /// Shutdown receiver
    shutdown_rx: Arc<tokio::sync::Mutex<Option<mpsc::Receiver<()>>>>,
}

#[cfg(unix)]
impl SignalHandler {
    /// Create a new signal handler
    pub fn new() -> Result<Self> {
        let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
        Ok(Self {
            receivers: Arc::new(RwLock::new(HashMap::new())),
            shutdown_tx,
            shutdown_rx: Arc::new(tokio::sync::Mutex::new(Some(shutdown_rx))),
        })
    }

    /// Register a handler for a signal
    pub async fn register(&self, sig: NixSignal, handler: impl Fn() + Send + 'static) -> Result<()> {
        let (tx, mut rx) = mpsc::channel(1);
        
        // Store sender
        self.receivers.write().await.insert(sig, tx);

        // Set up signal handler
        let sig_clone = sig;
        let receivers = self.receivers.clone();
        
        tokio::spawn(async move {
            let mut sig_stream = signal(SignalKind::from_raw(sig_clone as i32))
                .map_err(|e| error!("Failed to create signal stream: {}", e))
                .ok();
            
            if let Some(mut stream) = sig_stream {
                while stream.recv().await.is_some() {
                    // Notify all registered handlers
                    let receivers = receivers.read().await;
                    if let Some(tx) = receivers.get(&sig_clone) {
                        let _ = tx.send(()).await;
                    }
                }
            }
        });

        // Also set up low-level handler for proper signal handling
        unsafe {
            let action = SigAction::new(
                SigHandler::Handler(Box::new(move |_| {
                    // Low-level handler - just acknowledge
                })),
                SaFlags::empty(),
                SigSet::empty(),
            );
            nix::sys::signal::sigaction(sig, &action)
                .map_err(|e| error!("Failed to set signal handler: {}", e))
                .ok();
        }

        Ok(())
    }

    /// Wait for shutdown signal
    pub async fn wait_shutdown(&self) {
        let mut rx = self.shutdown_rx.lock().await.take();
        if let Some(mut rx) = rx {
            rx.recv().await;
        }
    }

    /// Trigger shutdown
    pub fn trigger_shutdown(&self) {
        let _ = self.shutdown_tx.try_send(());
    }

    /// Ignore a signal
    pub fn ignore(sig: NixSignal) -> Result<()> {
        unsafe {
            let action = SigAction::new(
                SigHandler::SigIgn,
                SaFlags::empty(),
                SigSet::empty(),
            );
            nix::sys::signal::sigaction(sig, &action)?;
        }
        Ok(())
    }

    /// Set default handler for a signal
    pub fn default(sig: NixSignal) -> Result<()> {
        unsafe {
            let action = SigAction::new(
                SigHandler::SigDfl,
                SaFlags::empty(),
                SigSet::empty(),
            );
            nix::sys::signal::sigaction(sig, &action)?;
        }
        Ok(())
    }

    /// Block a signal in current thread
    pub fn block(sig: NixSignal) -> Result<()> {
        let mut set = SigSet::empty();
        set.add(sig);
        nix::sys::signal::pthread_sigmask(nix::sys::signal::SigmaskHow::SIG_BLOCK, Some(&set), None)?;
        Ok(())
    }

    /// Unblock a signal in current thread
    pub fn unblock(sig: NixSignal) -> Result<()> {
        let mut set = SigSet::empty();
        set.add(sig);
        nix::sys::signal::pthread_sigmask(nix::sys::signal::SigmaskHow::SIG_UNBLOCK, Some(&set), None)?;
        Ok(())
    }

    /// Send signal to process
    pub fn send(pid: i32, sig: NixSignal) -> Result<()> {
        nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), sig)?;
        Ok(())
    }

    /// Send signal to process group
    pub fn send_group(pgid: i32, sig: NixSignal) -> Result<()> {
        nix::sys::signal::kill(nix::unistd::Pid::from_raw(-pgid), sig)?;
        Ok(())
    }

    /// Setup standard signal handlers for runit
    pub async fn setup_standard_handlers(&self) -> Result<()> {
        // Ignore SIGPIPE
        Self::ignore(NixSignal::SIGPIPE)?;

        // Handle SIGTERM/SIGINT for graceful shutdown
        self.register(NixSignal::SIGTERM, || {
            info!("Received SIGTERM, initiating shutdown");
        }).await?;

        self.register(NixSignal::SIGINT, || {
            info!("Received SIGINT, initiating shutdown");
        }).await?;

        // Handle SIGHUP for reload
        self.register(NixSignal::SIGHUP, || {
            info!("Received SIGHUP, reloading configuration");
        }).await?;

        // Handle SIGCHLD for child reaping
        self.register(NixSignal::SIGCHLD, || {
            // Handled by tokio's child reaping
        }).await?;

        Ok(())
    }
}

/// Signal utilities
#[cfg(unix)]
pub mod util {
    use super::*;

    /// Convert string to signal
    pub fn parse_signal(s: &str) -> Result<NixSignal> {
        match s.to_uppercase().as_str() {
            "HUP" | "SIGHUP" | "1" => Ok(NixSignal::SIGHUP),
            "INT" | "SIGINT" | "2" => Ok(NixSignal::SIGINT),
            "QUIT" | "SIGQUIT" | "3" => Ok(NixSignal::SIGQUIT),
            "ILL" | "SIGILL" | "4" => Ok(NixSignal::SIGILL),
            "TRAP" | "SIGTRAP" | "5" => Ok(NixSignal::SIGTRAP),
            "ABRT" | "SIGABRT" | "6" => Ok(NixSignal::SIGABRT),
            "BUS" | "SIGBUS" | "7" => Ok(NixSignal::SIGBUS),
            "FPE" | "SIGFPE" | "8" => Ok(NixSignal::SIGFPE),
            "KILL" | "SIGKILL" | "9" => Ok(NixSignal::SIGKILL),
            "USR1" | "SIGUSR1" | "10" => Ok(NixSignal::SIGUSR1),
            "SEGV" | "SIGSEGV" | "11" => Ok(NixSignal::SIGSEGV),
            "USR2" | "SIGUSR2" | "12" => Ok(NixSignal::SIGUSR2),
            "PIPE" | "SIGPIPE" | "13" => Ok(NixSignal::SIGPIPE),
            "ALRM" | "SIGALRM" | "14" => Ok(NixSignal::SIGALRM),
            "TERM" | "SIGTERM" | "15" => Ok(NixSignal::SIGTERM),
            "STKFLT" | "SIGSTKFLT" | "16" => Ok(NixSignal::SIGSTKFLT),
            "CHLD" | "SIGCHLD" | "17" => Ok(NixSignal::SIGCHLD),
            "CONT" | "SIGCONT" | "18" => Ok(NixSignal::SIGCONT),
            "STOP" | "SIGSTOP" | "19" => Ok(NixSignal::SIGSTOP),
            "TSTP" | "SIGTSTP" | "20" => Ok(NixSignal::SIGTSTP),
            "TTIN" | "SIGTTIN" | "21" => Ok(NixSignal::SIGTTIN),
            "TTOU" | "SIGTTOU" | "22" => Ok(NixSignal::SIGTTOU),
            "URG" | "SIGURG" | "23" => Ok(NixSignal::SIGURG),
            "XCPU" | "SIGXCPU" | "24" => Ok(NixSignal::SIGXCPU),
            "XFSZ" | "SIGXFSZ" | "25" => Ok(NixSignal::SIGXFSZ),
            "VTALRM" | "SIGVTALRM" | "26" => Ok(NixSignal::SIGVTALRM),
            "PROF" | "SIGPROF" | "27" => Ok(NixSignal::SIGPROF),
            "WINCH" | "SIGWINCH" | "28" => Ok(NixSignal::SIGWINCH),
            "IO" | "SIGIO" | "29" => Ok(NixSignal::SIGIO),
            "PWR" | "SIGPWR" | "30" => Ok(NixSignal::SIGPWR),
            "SYS" | "SIGSYS" | "31" => Ok(NixSignal::SIGSYS),
            _ => Err(Error::Signal(crate::error::SignalError::InvalidSignal(s.to_string()))),
        }
    }

    /// Get signal name
    pub fn signal_name(sig: NixSignal) -> &'static str {
        match sig {
            NixSignal::SIGHUP => "SIGHUP",
            NixSignal::SIGINT => "SIGINT",
            NixSignal::SIGQUIT => "SIGQUIT",
            NixSignal::SIGILL => "SIGILL",
            NixSignal::SIGTRAP => "SIGTRAP",
            NixSignal::SIGABRT => "SIGABRT",
            NixSignal::SIGBUS => "SIGBUS",
            NixSignal::SIGFPE => "SIGFPE",
            NixSignal::SIGKILL => "SIGKILL",
            NixSignal::SIGUSR1 => "SIGUSR1",
            NixSignal::SIGSEGV => "SIGSEGV",
            NixSignal::SIGUSR2 => "SIGUSR2",
            NixSignal::SIGPIPE => "SIGPIPE",
            NixSignal::SIGALRM => "SIGALRM",
            NixSignal::SIGTERM => "SIGTERM",
            NixSignal::SIGSTKFLT => "SIGSTKFLT",
            NixSignal::SIGCHLD => "SIGCHLD",
            NixSignal::SIGCONT => "SIGCONT",
            NixSignal::SIGSTOP => "SIGSTOP",
            NixSignal::SIGTSTP => "SIGTSTP",
            NixSignal::SIGTTIN => "SIGTTIN",
            NixSignal::SIGTTOU => "SIGTTOU",
            NixSignal::SIGURG => "SIGURG",
            NixSignal::SIGXCPU => "SIGXCPU",
            NixSignal::SIGXFSZ => "SIGXFSZ",
            NixSignal::SIGVTALRM => "SIGVTALRM",
            NixSignal::SIGPROF => "SIGPROF",
            NixSignal::SIGWINCH => "SIGWINCH",
            NixSignal::SIGIO => "SIGIO",
            NixSignal::SIGPWR => "SIGPWR",
            NixSignal::SIGSYS => "SIGSYS",
            _ => "UNKNOWN",
        }
    }

    /// Get signal number
    pub fn signal_number(sig: NixSignal) -> i32 {
        sig as i32
    }
}

/// Windows stub implementations
#[cfg(not(unix))]
pub struct SignalHandler;

#[cfg(not(unix))]
impl SignalHandler {
    pub fn new() -> Result<Self> {
        Ok(Self)
    }

    pub async fn register(&self, _sig: i32, _handler: impl Fn() + Send + 'static) -> Result<()> {
        Ok(())
    }

    pub async fn wait_shutdown(&self) {
        // On Windows, wait forever or until Ctrl+C
        tokio::signal::ctrl_c().await.ok();
    }

    pub fn trigger_shutdown(&self) {}

    pub fn ignore(_sig: i32) -> Result<()> { Ok(()) }
    pub fn default(_sig: i32) -> Result<()> { Ok(()) }
    pub fn block(_sig: i32) -> Result<()> { Ok(()) }
    pub fn unblock(_sig: i32) -> Result<()> { Ok(()) }
    pub fn send(_pid: i32, _sig: i32) -> Result<()> { Ok(()) }
    pub fn send_group(_pgid: i32, _sig: i32) -> Result<()> { Ok(()) }

    pub async fn setup_standard_handlers(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(not(unix))]
pub mod util {
    use super::*;

    pub fn parse_signal(s: &str) -> Result<i32> {
        match s.to_uppercase().as_str() {
            "TERM" | "SIGTERM" | "15" => Ok(15),
            "KILL" | "SIGKILL" | "9" => Ok(9),
            "INT" | "SIGINT" | "2" => Ok(2),
            "HUP" | "SIGHUP" | "1" => Ok(1),
            _ => Err(Error::Signal(crate::error::SignalError::InvalidSignal(s.to_string()))),
        }
    }

    pub fn signal_name(sig: i32) -> &'static str {
        match sig {
            15 => "SIGTERM",
            9 => "SIGKILL",
            2 => "SIGINT",
            1 => "SIGHUP",
            _ => "UNKNOWN",
        }
    }

    pub fn signal_number(sig: i32) -> i32 {
        sig
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn test_parse_signal() {
        assert_eq!(util::parse_signal("TERM").unwrap(), nix::sys::signal::Signal::SIGTERM);
        assert_eq!(util::parse_signal("SIGTERM").unwrap(), nix::sys::signal::Signal::SIGTERM);
        assert_eq!(util::parse_signal("15").unwrap(), nix::sys::signal::Signal::SIGTERM);
        assert_eq!(util::parse_signal("KILL").unwrap(), nix::sys::signal::Signal::SIGKILL);
        assert!(util::parse_signal("INVALID").is_err());
    }

    #[test]
    #[cfg(unix)]
    fn test_signal_name() {
        assert_eq!(util::signal_name(nix::sys::signal::Signal::SIGTERM), "SIGTERM");
        assert_eq!(util::signal_name(nix::sys::signal::Signal::SIGKILL), "SIGKILL");
    }

    #[test]
    #[cfg(unix)]
    fn test_signal_number() {
        assert_eq!(util::signal_number(nix::sys::signal::Signal::SIGTERM), 15);
        assert_eq!(util::signal_number(nix::sys::signal::Signal::SIGKILL), 9);
    }
}