//! JACK session management (JACK Session API)

use jack::{Client, ClientOptions, Control, Port, PortFlags};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::path::PathBuf;

use crate::error::{Error, Result};

/// Session state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Running,
    Saving,
    Saved,
    Error,
}

/// Session command types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCommand {
    Save,
    SaveTemplate,
    SaveAndQuit,
    Quit,
}

/// Session directory info
#[derive(Debug, Clone)]
pub struct SessionDirectory {
    pub path: PathBuf,
    pub uuid: String,
    pub client_name: String,
}

/// JACK session manager
pub struct JackSessionManager {
    client: Client,
    session_dir: Option<SessionDirectory>,
    state: Arc<Mutex<SessionState>>,
    save_callback: Arc<Mutex<Option<Box<dyn FnMut(&SessionDirectory) -> Result<()> + Send>>>>,
    callbacks: Arc<Mutex<SessionCallbacks>>,
}

struct SessionCallbacks {
    on_save: Option<Box<dyn FnMut(SessionCommand) -> Result<()> + Send>>,
    on_save_template: Option<Box<dyn FnMut(&SessionDirectory) -> Result<()> + Send>>,
    on_save_and_quit: Option<Box<dyn FnMut(&SessionDirectory) -> Result<()> + Send>>,
    on_quit: Option<Box<dyn FnMut() -> Result<()> + Send>>,
}

impl Default for SessionCallbacks {
    fn default() -> Self {
        Self {
            on_save: None,
            on_save_template: None,
            on_save_and_quit: None,
            on_quit: None,
        }
    }
}

impl JackSessionManager {
    /// Create new session manager
    pub fn new(client_name: &str) -> Result<Self> {
        let opts = ClientOptions::SESSION_ID | ClientOptions::NO_START_SERVER;
        let (client, _status) = Client::new(client_name, opts, None)?;

        Ok(Self {
            client,
            session_dir: None,
            state: Arc::new(Mutex::new(SessionState::Running)),
            save_callback: Arc::new(Mutex::new(None)),
            callbacks: Arc::new(Mutex::new(SessionCallbacks::default())),
        })
    }

    /// Set session save callback
    pub fn set_save_callback<F>(&mut self, callback: F)
    where
        F: FnMut(&SessionDirectory) -> Result<()> + Send + 'static,
    {
        *self.save_callback.lock().unwrap() = Some(Box::new(callback));
    }

    /// Set session command callbacks
    pub fn set_session_callbacks<F1, F2, F3, F4>(
        &mut self,
        on_save: F1,
        on_save_template: F2,
        on_save_and_quit: F3,
        on_quit: F4,
    )
    where
        F1: FnMut(SessionCommand) -> Result<()> + Send + 'static,
        F2: FnMut(&SessionDirectory) -> Result<()> + Send + 'static,
        F3: FnMut(&SessionDirectory) -> Result<()> + Send + 'static,
        F4: FnMut() -> Result<()> + Send + 'static,
    {
        let mut cb = self.callbacks.lock().unwrap();
        cb.on_save = Some(Box::new(on_save));
        cb.on_save_template = Some(Box::new(on_save_template));
        cb.on_save_and_quit = Some(Box::new(on_save_and_quit));
        cb.on_quit = Some(Box::new(on_quit));
    }

    /// Initialize session handling
    pub fn init(&mut self) -> Result<()> {
        // Register session callbacks
        let state = self.state.clone();
        let save_callback = self.save_callback.clone();
        let callbacks = self.callbacks.clone();

        self.client.set_session_callback(move |event| {
            match event {
                jack::SessionEvent::Save { flags, .. } => {
                    *state.lock().unwrap() = SessionState::Saving;
                    let cmd = if flags.contains(jack::SessionSaveFlags::TEMPLATE) {
                        SessionCommand::SaveTemplate
                    } else if flags.contains(jack::SessionSaveFlags::AND_QUIT) {
                        SessionCommand::SaveAndQuit
                    } else {
                        SessionCommand::Save
                    };

                    if let Some(cb) = &mut *callbacks.lock().unwrap().on_save {
                        let _ = cb(cmd);
                    }
                }
                jack::SessionEvent::SaveTemplate { path, .. } => {
                    *state.lock().unwrap() = SessionState::Saving;
                    let dir = SessionDirectory {
                        path: PathBuf::from(path),
                        uuid: String::new(), // Would be set by JACK
                        client_name: String::new(),
                    };
                    if let Some(cb) = &mut *callbacks.lock().unwrap().on_save_template {
                        let _ = cb(&dir);
                    }
                }
                jack::SessionEvent::SaveAndQuit { path, .. } => {
                    *state.lock().unwrap() = SessionState::Saving;
                    let dir = SessionDirectory {
                        path: PathBuf::from(path),
                        uuid: String::new(),
                        client_name: String::new(),
                    };
                    if let Some(cb) = &mut *callbacks.lock().unwrap().on_save_and_quit {
                        let _ = cb(&dir);
                    }
                }
                jack::SessionEvent::Quit => {
                    if let Some(cb) = &mut *callbacks.lock().unwrap().on_quit {
                        let _ = cb();
                    }
                }
            }
        });

        Ok(())
    }

    /// Reply to session save request
    pub fn save_complete(&self, uuid: &str, path: &str) -> Result<()> {
        self.client.session_reply(uuid, path, jack::SessionReplyType::Saved)?;
        *self.state.lock().unwrap() = SessionState::Saved;
        Ok(())
    }

    /// Reply to session save with error
    pub fn save_error(&self, uuid: &str, error: &str) -> Result<()> {
        self.client.session_reply(uuid, error, jack::SessionReplyType::Error)?;
        *self.state.lock().unwrap() = SessionState::Error;
        Ok(())
    }

    /// Get current session state
    pub fn state(&self) -> SessionState {
        *self.state.lock().unwrap()
    }

    /// Get session directory
    pub fn session_dir(&self) -> Option<&SessionDirectory> {
        self.session_dir.as_ref()
    }

    /// Set session directory
    pub fn set_session_dir(&mut self, dir: SessionDirectory) {
        self.session_dir = Some(dir);
    }

    /// Get client
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Get mutable client
    pub fn client_mut(&mut self) -> &mut Client {
        &mut self.client
    }
}

/// Session state serialization
pub mod serialize {
    use serde::{Deserialize, Serialize};
    use std::collections::HashMap;
    use std::path::PathBuf;

    /// Complete session state for a client
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct SessionState {
        pub client_name: String,
        pub uuid: String,
        pub session_dir: PathBuf,
        pub ports: Vec<PortState>,
        pub connections: Vec<ConnectionState>,
        pub metadata: HashMap<String, String>,
        pub custom_data: HashMap<String, serde_json::Value>,
    }

    /// Port state
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct PortState {
        pub name: String,
        pub port_type: String,
        pub flags: u32,
        pub aliases: Vec<String>,
        pub metadata: HashMap<String, String>,
        pub latency_range: Option<(u32, u32)>,
    }

    /// Connection state
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ConnectionState {
        pub source: String,
        pub destination: String,
    }

    impl SessionState {
        /// Create new session state
        pub fn new(client_name: &str, uuid: &str, session_dir: PathBuf) -> Self {
            Self {
                client_name: client_name.to_string(),
                uuid: uuid.to_string(),
                session_dir,
                ports: Vec::new(),
                connections: Vec::new(),
                metadata: HashMap::new(),
                custom_data: HashMap::new(),
            }
        }

        /// Add port state
        pub fn add_port(&mut self, port: PortState) {
            self.ports.push(port);
        }

        /// Add connection
        pub fn add_connection(&mut self, source: &str, destination: &str) {
            self.connections.push(ConnectionState {
                source: source.to_string(),
                destination: destination.to_string(),
            });
        }

        /// Save to file
        pub fn save<P: AsRef<std::path::Path>>(&self, path: P) -> Result<()> {
            let content = serde_json::to_string_pretty(self)?;
            std::fs::write(path, content)?;
            Ok(())
        }

        /// Load from file
        pub fn load<P: AsRef<std::path::Path>>(path: P) -> Result<Self> {
            let content = std::fs::read_to_string(path)?;
            Ok(serde_json::from_str(&content)?)
        }
    }

    /// Session manager for multiple clients
    pub struct SessionManager {
        sessions: HashMap<String, SessionState>,
        session_dir: PathBuf,
    }

    impl SessionManager {
        pub fn new(session_dir: PathBuf) -> Self {
            std::fs::create_dir_all(&session_dir).ok();
            Self {
                sessions: HashMap::new(),
                session_dir,
            }
        }

        pub fn register_session(&mut self, state: SessionState) {
            self.sessions.insert(state.uuid.clone(), state);
        }

        pub fn get_session(&self, uuid: &str) -> Option<&SessionState> {
            self.sessions.get(uuid)
        }

        pub fn remove_session(&mut self, uuid: &str) -> Option<SessionState> {
            self.sessions.remove(uuid)
        }

        pub fn list_sessions(&self) -> Vec<&SessionState> {
            self.sessions.values().collect()
        }

        pub fn save_all(&self) -> Result<()> {
            for session in self.sessions.values() {
                let path = self.session_dir.join(format!("{}.session", session.uuid));
                session.save(path)?;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_state_serialization() {
        use serialize::*;
        let mut state = SessionState::new("test-client", "test-uuid", PathBuf::from("/tmp/session"));
        state.add_port(PortState {
            name: "input".to_string(),
            port_type: "audio".to_string(),
            flags: 1,
            aliases: vec![],
            metadata: HashMap::new(),
            latency_range: None,
        });
        state.add_connection("system:capture_1", "test-client:input");

        // Test serialization
        let json = serde_json::to_string(&state).unwrap();
        assert!(json.contains("test-client"));
    }
}