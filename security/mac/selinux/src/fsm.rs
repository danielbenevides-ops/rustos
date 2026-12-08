//! SELinux Finite State Machine for Policy Transitions
//!
//! Provides a type-safe FSM for managing SELinux context transitions
//! during service lifecycle events.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use core::fmt;
use thiserror::Error;

/// FSM states for SELinux transitions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SelinuxState {
    /// Initial state before any policy load
    Uninitialized,
    /// Policy loaded, but not enforcing
    PolicyLoaded,
    /// Enforcing mode active
    Enforcing,
    /// Permissive mode active
    Permissive,
    /// Policy reload in progress
    Reloading,
    /// Error state
    Error,
}

/// FSM events
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SelinuxEvent {
    /// Load policy module
    LoadPolicy { module: String },
    /// Reload policy
    ReloadPolicy,
    /// Set enforcing mode
    SetEnforcing,
    /// Set permissive mode
    SetPermissive,
    /// Disable SELinux
    Disable,
    /// Enable SELinux
    Enable,
    /// Context transition request
    Transition { from: String, to: String, class: String },
    /// Policy violation detected
    Violation { context: String, class: String, perm: String },
    /// AVC denial
    AvcDenial { source: String, target: String, class: String, perm: String },
    /// Custom event
    Custom(String),
}

/// FSM transition result
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionResult {
    /// Transition successful, new state
    Success(SelinuxState),
    /// Transition not allowed in current state
    InvalidTransition,
    /// Transition failed with error
    Failed(String),
    /// Transition requires external action
    RequiresAction(String),
}

/// SELinux FSM
#[derive(Debug, Clone)]
pub struct SelinuxFsm {
    current_state: SelinuxState,
    transitions: BTreeMap<(SelinuxState, SelinuxEvent), TransitionResult>,
    history: Vec<(SelinuxState, SelinuxEvent, SelinuxState)>,
    policy_modules: BTreeMap<String, bool>,
}

impl Default for SelinuxFsm {
    fn default() -> Self {
        let mut fsm = Self {
            current_state: SelinuxState::Uninitialized,
            transitions: BTreeMap::new(),
            history: Vec::new(),
            policy_modules: BTreeMap::new(),
        };
        fsm.init_transitions();
        fsm
    }
}

impl SelinuxFsm {
    /// Create a new FSM
    pub fn new() -> Self {
        Self::default()
    }

    /// Initialize transition table
    fn init_transitions(&mut self) {
        use SelinuxState::*;
        use SelinuxEvent::*;

        // Uninitialized -> PolicyLoaded
        self.add_transition(Uninitialized, LoadPolicy { module: "base".into() }, TransitionResult::Success(PolicyLoaded));
        
        // PolicyLoaded -> Enforcing/Permissive
        self.add_transition(PolicyLoaded, SetEnforcing, TransitionResult::Success(Enforcing));
        self.add_transition(PolicyLoaded, SetPermissive, TransitionResult::Success(Permissive));
        
        // Enforcing <-> Permissive
        self.add_transition(Enforcing, SetPermissive, TransitionResult::Success(Permissive));
        self.add_transition(Permissive, SetEnforcing, TransitionResult::Success(Enforcing));
        
        // Enforcing/Permissive -> Reloading
        self.add_transition(Enforcing, ReloadPolicy, TransitionResult::Success(Reloading));
        self.add_transition(Permissive, ReloadPolicy, TransitionResult::Success(Reloading));
        
        // Reloading -> Enforcing/Permissive (after reload)
        self.add_transition(Reloading, LoadPolicy { module: "".into() }, TransitionResult::Success(Enforcing));
        
        // Any -> Error on violation
        for state in [Uninitialized, PolicyLoaded, Enforcing, Permissive, Reloading] {
            self.add_transition(state, Violation { context: "".into(), class: "".into(), perm: "".into() }, TransitionResult::Failed("policy violation".into()));
        }

        // Any -> Error on disable
        for state in [PolicyLoaded, Enforcing, Permissive, Reloading] {
            self.add_transition(state, Disable, TransitionResult::Success(Uninitialized));
        }

        // Context transitions only allowed in Enforcing/Permissive
        for state in [Enforcing, Permissive] {
            self.add_transition(state, Transition { from: "".into(), to: "".into(), class: "".into() }, TransitionResult::RequiresAction("compute_transition".into()));
        }

        // AVC denials logged but don't change state in Enforcing/Permissive
        for state in [Enforcing, Permissive] {
            self.add_transition(state, AvcDenial { source: "".into(), target: "".into(), class: "".into(), perm: "".into() }, TransitionResult::Success(state));
        }
    }

    /// Add a transition rule
    fn add_transition(&mut self, from: SelinuxState, event: SelinuxEvent, result: TransitionResult) {
        self.transitions.insert((from, event), result);
    }

    /// Get current state
    pub fn current_state(&self) -> SelinuxState {
        self.current_state
    }

    /// Process an event
    pub fn process_event(&mut self, event: SelinuxEvent) -> TransitionResult {
        let key = (self.current_state, event.clone());
        
        let result = self.transitions.get(&key).cloned()
            .unwrap_or(TransitionResult::InvalidTransition);

        match &result {
            TransitionResult::Success(new_state) => {
                self.record_transition(self.current_state, event, *new_state);
                self.current_state = *new_state;
            }
            TransitionResult::Failed(msg) => {
                self.record_transition(self.current_state, event, SelinuxState::Error);
                self.current_state = SelinuxState::Error;
            }
            TransitionResult::RequiresAction(_) => {
                // State doesn't change, but action is required
            }
            TransitionResult::InvalidTransition => {
                // No state change
            }
        }

        result
    }

    /// Record transition in history
    fn record_transition(&mut self, from: SelinuxState, event: SelinuxEvent, to: SelinuxState) {
        self.history.push((from, event, to));
        if self.history.len() > 1000 {
            self.history.remove(0);
        }
    }

    /// Get transition history
    pub fn history(&self) -> &[(SelinuxState, SelinuxEvent, SelinuxState)] {
        &self.history
    }

    /// Register a policy module
    pub fn register_module(&mut self, name: String, loaded: bool) {
        self.policy_modules.insert(name, loaded);
    }

    /// Check if module is loaded
    pub fn is_module_loaded(&self, name: &str) -> bool {
        self.policy_modules.get(name).copied().unwrap_or(false)
    }

    /// Get loaded modules
    pub fn loaded_modules(&self) -> Vec<String> {
        self.policy_modules.iter()
            .filter(|(_, &loaded)| loaded)
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Check if a transition is valid
    pub fn can_transition(&self, event: &SelinuxEvent) -> bool {
        self.transitions.contains_key(&(self.current_state, event.clone()))
    }

    /// Get valid events for current state
    pub fn valid_events(&self) -> Vec<SelinuxEvent> {
        self.transitions.keys()
            .filter(|(state, _)| *state == self.current_state)
            .map(|(_, event)| event.clone())
            .collect()
    }

    /// Reset to uninitialized
    pub fn reset(&mut self) {
        self.current_state = SelinuxState::Uninitialized;
        self.history.clear();
        self.policy_modules.clear();
    }
}

/// Context transition manager
pub struct TransitionManager {
    fsm: SelinuxFsm,
    allowed_transitions: BTreeMap<String, Vec<String>>,
}

impl TransitionManager {
    pub fn new() -> Self {
        Self {
            fsm: SelinuxFsm::new(),
            allowed_transitions: BTreeMap::new(),
        }
    }

    /// Add allowed transition rule
    pub fn allow_transition(&mut self, from: String, to: String) {
        self.allowed_transitions.entry(from).or_default().push(to);
    }

    /// Check if transition is allowed
    pub fn is_allowed(&self, from: &str, to: &str) -> bool {
        self.allowed_transitions.get(from)
            .map(|targets| targets.contains(&to.to_string()))
            .unwrap_or(false)
    }

    /// Request a context transition
    pub fn request_transition(&mut self, from: &str, to: &str, class: &str) -> TransitionResult {
        if !self.is_allowed(from, to) {
            return TransitionResult::Failed(format!("transition {} -> {} not allowed", from, to));
        }

        self.fsm.process_event(SelinuxEvent::Transition {
            from: from.to_string(),
            to: to.to_string(),
            class: class.to_string(),
        })
    }

    /// Get FSM reference
    pub fn fsm(&self) -> &SelinuxFsm {
        &self.fsm
    }

    /// Get mutable FSM reference
    pub fn fsm_mut(&mut self) -> &mut SelinuxFsm {
        &mut self.fsm
    }
}

/// Service lifecycle states for runit integration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ServiceState {
    Down,
    Starting,
    Running,
    Stopping,
    Failed,
    Maintenance,
}

/// Service context mapping
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceContext {
    pub service_name: String,
    pub runit_state: ServiceState,
    pub selinux_context: String,
    pub allowed_transitions: Vec<String>,
    pub required_capabilities: Vec<String>,
}

impl ServiceContext {
    pub fn new(service_name: &str, context: &str) -> Self {
        Self {
            service_name: service_name.to_string(),
            runit_state: ServiceState::Down,
            selinux_context: context.to_string(),
            allowed_transitions: Vec::new(),
            required_capabilities: Vec::new(),
        }
    }

    pub fn with_transitions(mut self, transitions: Vec<String>) -> Self {
        self.allowed_transitions = transitions;
        self
    }

    pub fn with_capabilities(mut self, caps: Vec<String>) -> Self {
        self.required_capabilities = caps;
        self
    }
}

/// Service context registry
pub struct ServiceRegistry {
    services: BTreeMap<String, ServiceContext>,
    fsm: SelinuxFsm,
}

impl ServiceRegistry {
    pub fn new() -> Self {
        Self {
            services: BTreeMap::new(),
            fsm: SelinuxFsm::new(),
        }
    }

    /// Register a service
    pub fn register(&mut self, service: ServiceContext) {
        self.services.insert(service.service_name.clone(), service);
    }

    /// Get service context
    pub fn get(&self, name: &str) -> Option<&ServiceContext> {
        self.services.get(name)
    }

    /// Get mutable service context
    pub fn get_mut(&mut self, name: &str) -> Option<&mut ServiceContext> {
        self.services.get_mut(name)
    }

    /// Update service runit state
    pub fn set_runit_state(&mut self, name: &str, state: ServiceState) -> bool {
        if let Some(svc) = self.services.get_mut(name) {
            svc.runit_state = state;
            true
        } else {
            false
        }
    }

    /// List all services
    pub fn list(&self) -> Vec<&ServiceContext> {
        self.services.values().collect()
    }

    /// Get services by state
    pub fn by_state(&self, state: ServiceState) -> Vec<&ServiceContext> {
        self.services.values().filter(|s| s.runit_state == state).collect()
    }

    /// Validate service transition
    pub fn validate_transition(&self, name: &str, new_state: ServiceState) -> Result<(), String> {
        let svc = self.services.get(name).ok_or("service not found")?;
        
        // Define valid state transitions
        let valid = match (svc.runit_state, new_state) {
            (ServiceState::Down, ServiceState::Starting) => true,
            (ServiceState::Starting, ServiceState::Running) => true,
            (ServiceState::Starting, ServiceState::Failed) => true,
            (ServiceState::Running, ServiceState::Stopping) => true,
            (ServiceState::Running, ServiceState::Maintenance) => true,
            (ServiceState::Stopping, ServiceState::Down) => true,
            (ServiceState::Stopping, ServiceState::Failed) => true,
            (ServiceState::Failed, ServiceState::Down) => true,
            (ServiceState::Failed, ServiceState::Starting) => true,
            (ServiceState::Maintenance, ServiceState::Running) => true,
            (ServiceState::Maintenance, ServiceState::Down) => true,
            _ => false,
        };

        if valid {
            Ok(())
        } else {
            Err(format!("invalid transition: {:?} -> {:?}", svc.runit_state, new_state))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fsm_initial_state() {
        let fsm = SelinuxFsm::new();
        assert_eq!(fsm.current_state(), SelinuxState::Uninitialized);
    }

    #[test]
    fn test_fsm_load_policy() {
        let mut fsm = SelinuxFsm::new();
        let result = fsm.process_event(SelinuxEvent::LoadPolicy { module: "base".into() });
        assert_eq!(result, TransitionResult::Success(SelinuxState::PolicyLoaded));
        assert_eq!(fsm.current_state(), SelinuxState::PolicyLoaded);
    }

    #[test]
    fn test_fsm_enforcing() {
        let mut fsm = SelinuxFsm::new();
        fsm.process_event(SelinuxEvent::LoadPolicy { module: "base".into() });
        let result = fsm.process_event(SelinuxEvent::SetEnforcing);
        assert_eq!(result, TransitionResult::Success(SelinuxState::Enforcing));
        assert_eq!(fsm.current_state(), SelinuxState::Enforcing);
    }

    #[test]
    fn test_fsm_invalid_transition() {
        let mut fsm = SelinuxFsm::new();
        let result = fsm.process_event(SelinuxEvent::SetEnforcing);
        assert_eq!(result, TransitionResult::InvalidTransition);
    }

    #[test]
    fn test_transition_manager() {
        let mut tm = TransitionManager::new();
        tm.allow_transition("init_t".into(), "sshd_t".into());
        assert!(tm.is_allowed("init_t", "sshd_t"));
        assert!(!tm.is_allowed("init_t", "httpd_t"));
    }

    #[test]
    fn test_service_registry() {
        let mut reg = ServiceRegistry::new();
        let svc = ServiceContext::new("sshd", "system_u:system_r:sshd_t:s0")
            .with_transitions(vec!["init_t".into()])
            .with_capabilities(vec!["CAP_NET_BIND_SERVICE".into()]);
        reg.register(svc);

        assert!(reg.get("sshd").is_some());
        assert_eq!(reg.get("sshd").unwrap().selinux_context, "system_u:system_r:sshd_t:s0");
    }

    #[test]
    fn test_service_state_transitions() {
        let mut reg = ServiceRegistry::new();
        reg.register(ServiceContext::new("test", "test_t"));

        assert!(reg.validate_transition("test", ServiceState::Starting).is_ok());
        assert!(reg.set_runit_state("test", ServiceState::Starting));
        assert!(reg.validate_transition("test", ServiceState::Running).is_ok());
        assert!(reg.set_runit_state("test", ServiceState::Running));
        assert!(reg.validate_transition("test", ServiceState::Stopping).is_ok());
        assert!(reg.validate_transition("test", ServiceState::Down).is_err()); // Must stop first
    }
}