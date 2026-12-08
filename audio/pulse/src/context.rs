//! PulseAudio context wrapper

use libpulse_binding::context::{Context, ContextFlags, State};
use libpulse_binding::mainloop::Mainloop;
use libpulse_binding::proplist::Proplist;
use std::sync::{Arc, Mutex};
use std::collections::HashMap;

use crate::error::{Error, Result};

/// PulseAudio context wrapper with state management
pub struct PulseContext {
    context: Context,
    mainloop: Arc<Mainloop>,
    state: Arc<Mutex<State>>,
    server_info: Arc<Mutex<Option<ServerInfo>>>,
    sink_list: Arc<Mutex<Vec<SinkInfo>>>,
    source_list: Arc<Mutex<Vec<SourceInfo>>>,
    module_list: Arc<Mutex<Vec<ModuleInfo>>>,
    card_list: Arc<Mutex<Vec<CardInfo>>>,
}

#[derive(Debug, Clone)]
pub struct ServerInfo {
    pub name: String,
    pub version: String,
    pub user_name: String,
    pub host_name: String,
    pub default_sink: String,
    pub default_source: String,
    pub cookie: u32,
}

#[derive(Debug, Clone)]
pub struct SinkInfo {
    pub index: u32,
    pub name: String,
    pub description: String,
    pub sample_spec: libpulse_binding::sample::SampleSpec,
    pub channel_map: libpulse_binding::channelmap::ChannelMap,
    pub volume: libpulse_binding::volume::Volume,
    pub mute: bool,
    pub latency: u64,
    pub driver: String,
    pub flags: u32,
    pub proplist: Proplist,
}

#[derive(Debug, Clone)]
pub struct SourceInfo {
    pub index: u32,
    pub name: String,
    pub description: String,
    pub sample_spec: libpulse_binding::sample::SampleSpec,
    pub channel_map: libpulse_binding::channelmap::ChannelMap,
    pub volume: libpulse_binding::volume::Volume,
    pub mute: bool,
    pub latency: u64,
    pub driver: String,
    pub flags: u32,
    pub proplist: Proplist,
}

#[derive(Debug, Clone)]
pub struct ModuleInfo {
    pub index: u32,
    pub name: String,
    pub argument: String,
    pub usage_counter: i32,
    pub auto_unload: bool,
}

#[derive(Debug, Clone)]
pub struct CardInfo {
    pub index: u32,
    pub name: String,
    pub driver: String,
    pub proplist: Proplist,
    pub profiles: Vec<CardProfile>,
    pub active_profile: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CardProfile {
    pub name: String,
    pub description: String,
    pub n_sinks: u32,
    pub n_sources: u32,
    pub priority: u32,
}

impl PulseContext {
    /// Create a new PulseAudio context
    pub fn new(name: &str) -> Result<Self> {
        let mainloop = Mainloop::new()?;
        let proplist = Proplist::new()?;
        proplist.set_str(libpulse_binding::proplist::properties::APPLICATION_NAME, name)?;
        proplist.set_str(libpulse_binding::proplist::properties::APPLICATION_VERSION, "0.1.0")?;

        let context = Context::new_with_proplist(&mainloop, name, &proplist)?;

        let state = Arc::new(Mutex::new(State::Unconnected));
        let server_info = Arc::new(Mutex::new(None));
        let sink_list = Arc::new(Mutex::new(Vec::new()));
        let source_list = Arc::new(Mutex::new(Vec::new()));
        let module_list = Arc::new(Mutex::new(Vec::new()));
        let card_list = Arc::new(Mutex::new(Vec::new()));

        let mut ctx = Self {
            context,
            mainloop: Arc::new(mainloop),
            state,
            server_info,
            sink_list,
            source_list,
            module_list,
            card_list,
        };

        ctx.setup_state_callback()?;
        ctx.setup_callbacks()?;

        Ok(ctx)
    }

    /// Connect to PulseAudio server
    pub fn connect(&mut self, server: Option<&str>, flags: ContextFlags) -> Result<()> {
        self.context.connect(server, flags, None)?;
        self.wait_for_state(State::Ready)?;
        self.update_server_info()?;
        self.update_sink_list()?;
        self.update_source_list()?;
        self.update_module_list()?;
        self.update_card_list()?;
        Ok(())
    }

    /// Connect to default server
    pub fn connect_default(&mut self) -> Result<()> {
        self.connect(None, ContextFlags::NOFLAGS)
    }

    /// Set up state change callback
    fn setup_state_callback(&mut self) -> Result<()> {
        let state = self.state.clone();
        let mainloop = self.mainloop.clone();

        self.context.set_state_callback(Some(Box::new(move || {
            let ctx_state = context.get_state();
            *state.lock().unwrap() = ctx_state;
            if matches!(ctx_state, State::Ready | State::Failed | State::Terminated) {
                mainloop.quit(std::sync::atomic::Ordering::Relaxed);
            }
        })));

        Ok(())
    }

    /// Set up various callbacks
    fn setup_callbacks(&mut self) -> Result<()> {
        // Server info callback
        let server_info = self.server_info.clone();
        self.context.set_server_info_callback(Some(Box::new(move |info| {
            if let Some(info) = info {
                *server_info.lock().unwrap() = Some(ServerInfo {
                    name: info.get_name().to_string(),
                    version: info.get_version().to_string(),
                    user_name: info.get_user_name().to_string(),
                    host_name: info.get_host_name().to_string(),
                    default_sink: info.get_default_sink_name().to_string(),
                    default_source: info.get_default_source_name().to_string(),
                    cookie: info.get_cookie(),
                });
            }
        })));

        // Sink list callback
        let sink_list = self.sink_list.clone();
        self.context.set_sink_info_callback(Some(Box::new(move |info, eol| {
            if eol == 0 {
                if let Some(info) = info {
                    sink_list.lock().unwrap().push(SinkInfo {
                        index: info.get_index(),
                        name: info.get_name().to_string(),
                        description: info.get_description().to_string(),
                        sample_spec: *info.get_sample_spec(),
                        channel_map: *info.get_channel_map(),
                        volume: *info.get_volume(),
                        mute: info.get_mute(),
                        latency: info.get_latency(),
                        driver: info.get_driver().to_string(),
                        flags: info.get_flags(),
                        proplist: info.get_proplist().clone(),
                    });
                }
            }
        })));

        // Source list callback
        let source_list = self.source_list.clone();
        self.context.set_source_info_callback(Some(Box::new(move |info, eol| {
            if eol == 0 {
                if let Some(info) = info {
                    source_list.lock().unwrap().push(SourceInfo {
                        index: info.get_index(),
                        name: info.get_name().to_string(),
                        description: info.get_description().to_string(),
                        sample_spec: *info.get_sample_spec(),
                        channel_map: *info.get_channel_map(),
                        volume: *info.get_volume(),
                        mute: info.get_mute(),
                        latency: info.get_latency(),
                        driver: info.get_driver().to_string(),
                        flags: info.get_flags(),
                        proplist: info.get_proplist().clone(),
                    });
                }
            }
        })));

        // Module list callback
        let module_list = self.module_list.clone();
        self.context.set_module_info_callback(Some(Box::new(move |info, eol| {
            if eol == 0 {
                if let Some(info) = info {
                    module_list.lock().unwrap().push(ModuleInfo {
                        index: info.get_index(),
                        name: info.get_name().to_string(),
                        argument: info.get_argument().to_string(),
                        usage_counter: info.get_usage_counter(),
                        auto_unload: info.get_auto_unload(),
                    });
                }
            }
        })));

        // Card list callback
        let card_list = self.card_list.clone();
        self.context.set_card_info_callback(Some(Box::new(move |info, eol| {
            if eol == 0 {
                if let Some(info) = info {
                    let profiles = info.get_profiles()
                        .iter()
                        .map(|p| CardProfile {
                            name: p.get_name().to_string(),
                            description: p.get_description().to_string(),
                            n_sinks: p.get_n_sinks(),
                            n_sources: p.get_n_sources(),
                            priority: p.get_priority(),
                        })
                        .collect();

                    card_list.lock().unwrap().push(CardInfo {
                        index: info.get_index(),
                        name: info.get_name().to_string(),
                        driver: info.get_driver().to_string(),
                        proplist: info.get_proplist().clone(),
                        profiles,
                        active_profile: info.get_active_profile().map(|s| s.to_string()),
                    });
                }
            }
        })));

        Ok(())
    }

    /// Wait for a specific state
    fn wait_for_state(&self, target: State) -> Result<()> {
        loop {
            self.mainloop.iterate(true)?;
            let current = *self.state.lock().unwrap();
            if current == target {
                return Ok(());
            }
            if current == State::Failed || current == State::Terminated {
                return Err(Error::Context("Context failed or terminated".to_string()));
            }
        }
    }

    /// Update server info
    fn update_server_info(&self) -> Result<()> {
        let op = self.context.get_server_info()?;
        self.wait_for_operation(op)
    }

    /// Update sink list
    fn update_sink_list(&self) -> Result<()> {
        *self.sink_list.lock().unwrap() = Vec::new();
        let op = self.context.get_sink_info_list()?;
        self.wait_for_operation(op)
    }

    /// Update source list
    fn update_source_list(&self) -> Result<()> {
        *self.source_list.lock().unwrap() = Vec::new();
        let op = self.context.get_source_info_list()?;
        self.wait_for_operation(op)
    }

    /// Update module list
    fn update_module_list(&self) -> Result<()> {
        *self.module_list.lock().unwrap() = Vec::new();
        let op = self.context.get_module_info_list()?;
        self.wait_for_operation(op)
    }

    /// Update card list
    fn update_card_list(&self) -> Result<()> {
        *self.card_list.lock().unwrap() = Vec::new();
        let op = self.context.get_card_info_list()?;
        self.wait_for_operation(op)
    }

    /// Wait for an operation to complete
    fn wait_for_operation(&self, op: libpulse_binding::operation::Operation) -> Result<()> {
        loop {
            self.mainloop.iterate(true)?;
            let state = op.get_state();
            if state == libpulse_binding::operation::State::Done {
                return Ok(());
            }
            if state == libpulse_binding::operation::State::Cancelled {
                return Err(Error::OperationFailed("Operation cancelled".to_string()));
            }
        }
    }

    /// Get current context state
    pub fn state(&self) -> State {
        *self.state.lock().unwrap()
    }

    /// Get server info
    pub fn server_info(&self) -> Option<ServerInfo> {
        self.server_info.lock().unwrap().clone()
    }

    /// Get all sinks
    pub fn sinks(&self) -> Vec<SinkInfo> {
        self.sink_list.lock().unwrap().clone()
    }

    /// Get sink by name
    pub fn sink_by_name(&self, name: &str) -> Option<SinkInfo> {
        self.sinks().into_iter().find(|s| s.name == name)
    }

    /// Get default sink
    pub fn default_sink(&self) -> Option<SinkInfo> {
        self.server_info()
            .and_then(|si| self.sink_by_name(&si.default_sink))
    }

    /// Get all sources
    pub fn sources(&self) -> Vec<SourceInfo> {
        self.source_list.lock().unwrap().clone()
    }

    /// Get source by name
    pub fn source_by_name(&self, name: &str) -> Option<SourceInfo> {
        self.sources().into_iter().find(|s| s.name == name)
    }

    /// Get default source
    pub fn default_source(&self) -> Option<SourceInfo> {
        self.server_info()
            .and_then(|si| self.source_by_name(&si.default_source))
    }

    /// Get all modules
    pub fn modules(&self) -> Vec<ModuleInfo> {
        self.module_list.lock().unwrap().clone()
    }

    /// Get all cards
    pub fn cards(&self) -> Vec<CardInfo> {
        self.card_list.lock().unwrap().clone()
    }

    /// Set default sink
    pub fn set_default_sink(&self, name: &str) -> Result<()> {
        let op = self.context.set_default_sink(name, None)?;
        self.wait_for_operation(op)
    }

    /// Set default source
    pub fn set_default_source(&self, name: &str) -> Result<()> {
        let op = self.context.set_default_source(name, None)?;
        self.wait_for_operation(op)
    }

    /// Set sink volume
    pub fn set_sink_volume(&self, name: &str, volume: &libpulse_binding::volume::Volume) -> Result<()> {
        let op = self.context.set_sink_volume_by_name(name, volume, None)?;
        self.wait_for_operation(op)
    }

    /// Set source volume
    pub fn set_source_volume(&self, name: &str, volume: &libpulse_binding::volume::Volume) -> Result<()> {
        let op = self.context.set_source_volume_by_name(name, volume, None)?;
        self.wait_for_operation(op)
    }

    /// Set sink mute
    pub fn set_sink_mute(&self, name: &str, mute: bool) -> Result<()> {
        let op = self.context.set_sink_mute_by_name(name, mute, None)?;
        self.wait_for_operation(op)
    }

    /// Set source mute
    pub fn set_source_mute(&self, name: &str, mute: bool) -> Result<()> {
        let op = self.context.set_source_mute_by_name(name, mute, None)?;
        self.wait_for_operation(op)
    }

    /// Load a module
    pub fn load_module(&self, name: &str, args: &str) -> Result<u32> {
        let op = self.context.load_module(name, args, None)?;
        self.wait_for_operation(op)?;
        // Module index would be returned in callback
        Ok(0)
    }

    /// Unload a module
    pub fn unload_module(&self, index: u32) -> Result<()> {
        let op = self.context.unload_module(index, None)?;
        self.wait_for_operation(op)
    }

    /// Set card profile
    pub fn set_card_profile(&self, card: &str, profile: &str) -> Result<()> {
        let op = self.context.set_card_profile(card, profile, None)?;
        self.wait_for_operation(op)
    }

    /// Get the underlying context
    pub fn inner(&self) -> &Context {
        &self.context
    }

    /// Get the mainloop
    pub fn mainloop(&self) -> &Mainloop {
        &self.mainloop
    }

    /// Disconnect from server
    pub fn disconnect(&mut self) {
        self.context.disconnect();
    }
}

impl Drop for PulseContext {
    fn drop(&mut self) {
        self.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_creation() {
        let ctx = PulseContext::new("test");
        assert!(ctx.is_ok());
    }
}