//! PulseAudio main loop integration

use libpulse_binding::mainloop::{Mainloop, MainloopApi};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::error::{Error, Result};

/// Main loop wrapper with integration helpers
pub struct PulseMainloop {
    mainloop: Mainloop,
    running: Arc<Mutex<bool>>,
}

impl PulseMainloop {
    /// Create a new main loop
    pub fn new() -> Result<Self> {
        let mainloop = Mainloop::new()?;
        Ok(Self {
            mainloop,
            running: Arc::new(Mutex::new(false)),
        })
    }

    /// Get the mainloop API
    pub fn api(&self) -> MainloopApi {
        self.mainloop.get_api()
    }

    /// Run the main loop (blocking)
    pub fn run(&self) -> Result<()> {
        *self.running.lock().unwrap() = true;
        let mut retval = 0;
        self.mainloop.run(&mut retval)?;
        *self.running.lock().unwrap() = false;
        if retval < 0 {
            return Err(Error::OperationFailed(format!("Mainloop returned error: {}", retval)));
        }
        Ok(())
    }

    /// Run one iteration
    pub fn iterate(&self, block: bool) -> Result<i32> {
        Ok(self.mainloop.iterate(block)?)
    }

    /// Prepare for polling
    pub fn prepare(&self) -> Result<i32> {
        Ok(self.mainloop.prepare()?)
    }

    /// Poll for events
    pub fn poll(&self, timeout: Option<Duration>) -> Result<i32> {
        let timeout_ms = timeout.map(|d| d.as_millis() as i32).unwrap_or(-1);
        Ok(self.mainloop.poll(timeout_ms)?)
    }

    /// Dispatch events
    pub fn dispatch(&self) -> Result<i32> {
        Ok(self.mainloop.dispatch()?)
    }

    /// Quit the main loop
    pub fn quit(&self, retval: i32) {
        self.mainloop.quit(retval);
        *self.running.lock().unwrap() = false;
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.lock().unwrap()
    }

    /// Get poll file descriptors
    pub fn poll_fds(&self) -> Vec<libc::pollfd> {
        self.mainloop.get_pollfd()
    }

    /// Enable/disable a file descriptor
    pub fn enable_fd(&self, fd: libc::c_int, events: libc::c_short) {
        self.mainloop.enable_fd(fd, events);
    }

    /// Disable a file descriptor
    pub fn disable_fd(&self, fd: libc::c_int) {
        self.mainloop.disable_fd(fd);
    }

    /// Add a time event
    pub fn time_new(&self, tv: &libpulse_binding::timeval::Timeval, callback: impl FnMut() + Send + 'static) -> Result<libpulse_binding::mainloop::TimeEvent> {
        Ok(self.mainloop.time_new(tv, callback)?)
    }

    /// Free a time event
    pub fn time_free(&self, event: libpulse_binding::mainloop::TimeEvent) {
        self.mainloop.time_free(event);
    }

    /// Restart a time event
    pub fn time_restart(&self, event: libpulse_binding::mainloop::TimeEvent, tv: &libpulse_binding::timeval::Timeval) {
        self.mainloop.time_restart(event, tv);
    }

    /// Get the underlying mainloop
    pub fn inner(&self) -> &Mainloop {
        &self.mainloop
    }
}

impl Default for PulseMainloop {
    fn default() -> Self {
        Self::new().unwrap()
    }
}

/// Threaded main loop for async integration
pub struct ThreadedMainloop {
    mainloop: libpulse_binding::thread_mainloop::ThreadedMainloop,
}

impl ThreadedMainloop {
    /// Create a new threaded main loop
    pub fn new() -> Result<Self> {
        let mainloop = libpulse_binding::thread_mainloop::ThreadedMainloop::new()?;
        Ok(Self { mainloop })
    }

    /// Start the main loop thread
    pub fn start(&mut self) -> Result<()> {
        self.mainloop.start()?;
        Ok(())
    }

    /// Stop the main loop thread
    pub fn stop(&mut self) {
        self.mainloop.stop();
    }

    /// Lock the main loop
    pub fn lock(&self) {
        self.mainloop.lock();
    }

    /// Unlock the main loop
    pub fn unlock(&self) {
        self.mainloop.unlock();
    }

    /// Wait for a condition
    pub fn wait(&self) {
        self.mainloop.wait();
    }

    /// Signal the main loop
    pub fn signal(&self, wait_for_accept: bool) {
        self.mainloop.signal(wait_for_accept);
    }

    /// Get the mainloop API
    pub fn api(&self) -> MainloopApi {
        self.mainloop.get_api()
    }

    /// Get the underlying threaded mainloop
    pub fn inner(&self) -> &libpulse_binding::thread_mainloop::ThreadedMainloop {
        &self.mainloop
    }
}

impl Default for ThreadedMainloop {
    fn default() -> Self {
        Self::new().unwrap()
    }
}

impl Drop for ThreadedMainloop {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Async main loop integration for tokio
#[cfg(feature = "async")]
pub mod async_integration {
    use super::*;
    use tokio::sync::mpsc;
    use std::task::{Context, Poll, Waker};
    use std::pin::Pin;
    use std::future::Future;

    /// Future that completes when the main loop has events
    pub struct MainloopFuture {
        mainloop: Arc<Mutex<Mainloop>>,
        waker: Option<Waker>,
    }

    impl MainloopFuture {
        pub fn new(mainloop: Arc<Mutex<Mainloop>>) -> Self {
            Self { mainloop, waker: None }
        }
    }

    impl Future for MainloopFuture {
        type Output = Result<()>;

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            self.waker = Some(cx.waker().clone());

            let mut ml = self.mainloop.lock().unwrap();
            match ml.iterate(false) {
                Ok(_) => Poll::Ready(Ok(())),
                Err(e) => Poll::Ready(Err(Error::from(e))),
            }
        }
    }

    /// Run a future with the main loop
    pub async fn run_with_mainloop<F, T>(mainloop: Arc<Mutex<Mainloop>>, future: F) -> Result<T>
    where
        F: Future<Output = Result<T>>,
    {
        // This is a simplified version - real implementation would
        // properly integrate with tokio's reactor
        future.await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mainloop_creation() {
        let ml = PulseMainloop::new();
        assert!(ml.is_ok());
    }

    #[test]
    fn test_threaded_mainloop() {
        let mut ml = ThreadedMainloop::new().unwrap();
        ml.start().unwrap();
        ml.stop();
    }
}