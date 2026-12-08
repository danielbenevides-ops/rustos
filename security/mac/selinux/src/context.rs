//! SELinux Security Context Representation
//!
//! Provides safe parsing, manipulation, and comparison of SELinux contexts.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use core::fmt;
use core::str::FromStr;
use thiserror::Error;

/// SELinux security context: `user:role:type:level`
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecurityContext {
    /// SELinux user (e.g., `system_u`, `user_u`, `unconfined_u`)
    pub user: String,
    /// SELinux role (e.g., `object_r`, `system_r`, `sysadm_r`)
    pub role: String,
    /// SELinux type (e.g., `httpd_t`, `init_t`, `sshd_t`)
    pub type_: String,
    /// MLS/MCS level (e.g., `s0`, `s0:c10.c20`)
    pub level: String,
}

/// Errors related to security context parsing
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum ContextError {
    #[error("Invalid context format: expected 'user:role:type:level', got '{0}'")]
    InvalidFormat(String),
    #[error("Empty context component: {0}")]
    EmptyComponent(String),
    #[error("Invalid MLS level format: {0}")]
    InvalidLevel(String),
    #[error("Context too long: max 255 characters")]
    TooLong,
}

impl SecurityContext {
    /// Maximum length of a context string
    pub const MAX_LENGTH: usize = 255;

    /// Create a new security context from components
    pub fn new(user: impl Into<String>, role: impl Into<String>, type_: impl Into<String>, level: impl Into<String>) -> Result<Self, ContextError> {
        let ctx = Self {
            user: user.into(),
            role: role.into(),
            type_: type_.into(),
            level: level.into(),
        };
        ctx.validate()?;
        Ok(ctx)
    }

    /// Create from raw context string
    pub fn from_str(s: &str) -> Result<Self, ContextError> {
        if s.len() > Self::MAX_LENGTH {
            return Err(ContextError::TooLong);
        }

        let parts: Vec<&str> = s.splitn(4, ':').collect();
        if parts.len() != 4 {
            return Err(ContextError::InvalidFormat(s.to_string()));
        }

        let ctx = Self {
            user: parts[0].to_string(),
            role: parts[1].to_string(),
            type_: parts[2].to_string(),
            level: parts[2].to_string(), // This will be overwritten
        };
        ctx.validate()?;
        // Fix level
        Ok(Self {
            user: parts[0].to_string(),
            role: parts[1].to_string(),
            type_: parts[2].to_string(),
            level: parts[3].to_string(),
        })
    }

    /// Parse context from C string pointer (for FFI)
    pub unsafe fn from_ptr(ptr: *const libc::c_char) -> Result<Self, ContextError> {
        if ptr.is_null() {
            return Err(ContextError::InvalidFormat("null pointer".to_string()));
        }
        let cstr = core::ffi::CStr::from_ptr(ptr);
        Self::from_str(core::str::from_utf8(cstr.to_bytes()).map_err(|_| {
            ContextError::InvalidFormat("invalid UTF-8".to_string())
        })?)
    }

    /// Get pointer to C string for FFI
    pub fn as_ptr(&self) -> *const libc::c_char {
        // This is a helper - the actual C string should be created via CString
        core::ptr::null()
    }

    /// Convert to CString for FFI
    pub fn to_cstring(&self) -> Result<core::ffi::CString, core::ffi::NulError> {
        core::ffi::CString::new(self.to_string())
    }

    /// Validate context components
    fn validate(&self) -> Result<(), ContextError> {
        if self.user.is_empty() {
            return Err(ContextError::EmptyComponent("user".to_string()));
        }
        if self.role.is_empty() {
            return Err(ContextError::EmptyComponent("role".to_string()));
        }
        if self.type_.is_empty() {
            return Err(ContextError::EmptyComponent("type".to_string()));
        }
        if self.level.is_empty() {
            return Err(ContextError::EmptyComponent("level".to_string()));
        }
        // Validate MLS level format
        self.validate_level()?;
        Ok(())
    }

    /// Validate MLS/MCS level format
    fn validate_level(&self) -> Result<(), ContextError> {
        // Basic validation: s<sensitivity>[:c<category>[.c<category>]]*
        if !self.level.starts_with('s') {
            return Err(ContextError::InvalidLevel("must start with 's'".to_string()));
        }
        let parts: Vec<&str> = self.level[1..].split(':').collect();
        if parts.is_empty() {
            return Err(ContextError::InvalidLevel("missing sensitivity".to_string()));
        }
        // Sensitivity must be numeric
        if parts[0].parse::<u32>().is_err() {
            return Err(ContextError::InvalidLevel("invalid sensitivity".to_string()));
        }
        // Categories
        if parts.len() > 1 {
            for cat in parts[1].split('.') {
                if !cat.starts_with('c') || cat[1..].parse::<u32>().is_err() {
                    return Err(ContextError::InvalidLevel(format!("invalid category: {}", cat)));
                }
            }
        }
        Ok(())
    }

    /// Check if this context dominates another (MLS)
    pub fn dominates(&self, other: &SecurityContext) -> bool {
        if self.user != other.user || self.role != other.role || self.type_ != other.type_ {
            return false;
        }
        self.level_dominates(&other.level)
    }

    /// Check if level dominates another level
    fn level_dominates(&self, other: &str) -> bool {
        // Simplified: compare sensitivity and categories
        let self_parts: Vec<&str> = self.level[1..].split(':').collect();
        let other_parts: Vec<&str> = other[1..].split(':').collect();

        let self_sens = self_parts[0].parse::<u32>().unwrap_or(0);
        let other_sens = other_parts[0].parse::<u32>().unwrap_or(0);

        if self_sens < other_sens {
            return false;
        }

        if self_sens > other_sens {
            return true;
        }

        // Same sensitivity, compare categories
        if self_parts.len() < 2 && other_parts.len() < 2 {
            return true;
        }
        if self_parts.len() < 2 {
            return false;
        }
        if other_parts.len() < 2 {
            return true;
        }

        let self_cats: Vec<u32> = self_parts[1].split('.').filter_map(|c| c[1..].parse().ok()).collect();
        let other_cats: Vec<u32> = other_parts[1].split('.').filter_map(|c| c[1..].parse().ok()).collect();

        other_cats.iter().all(|c| self_cats.contains(c))
    }

    /// Create a context for the kernel
    pub fn kernel() -> Self {
        Self {
            user: "system_u".to_string(),
            role: "system_r".to_string(),
            type_: "kernel_t".to_string(),
            level: "s0".to_string(),
        }
    }

    /// Create a context for init
    pub fn init() -> Self {
        Self {
            user: "system_u".to_string(),
            role: "system_r".to_string(),
            type_: "init_t".to_string(),
            level: "s0".to_string(),
        }
    }

    /// Create a context for unconfined domain
    pub fn unconfined() -> Self {
        Self {
            user: "unconfined_u".to_string(),
            role: "unconfined_r".to_string(),
            type_: "unconfined_t".to_string(),
            level: "s0".to_string(),
        }
    }

    /// Create a context for a specific service type
    pub fn service(service_type: &str) -> Result<Self, ContextError> {
        Self::new("system_u", "system_r", service_type, "s0")
    }

    /// Get the type component (most commonly used for policy decisions)
    pub fn type_name(&self) -> &str {
        &self.type_
    }

    /// Check if this is an unconfined context
    pub fn is_unconfined(&self) -> bool {
        self.type_ == "unconfined_t" || self.role == "unconfined_r"
    }

    /// Check if this is a system context
    pub fn is_system(&self) -> bool {
        self.user == "system_u"
    }

    /// Get MLS sensitivity level
    pub fn sensitivity(&self) -> u32 {
        self.level[1..].split(':').next().and_then(|s| s.parse().ok()).unwrap_or(0)
    }

    /// Get MCS categories
    pub fn categories(&self) -> Vec<u32> {
        self.level.split(':').nth(1)
            .map(|cats| cats.split('.').filter_map(|c| c.strip_prefix('c').and_then(|n| n.parse().ok())).collect())
            .unwrap_or_default()
    }
}

impl fmt::Display for SecurityContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}:{}", self.user, self.role, self.type_, self.level)
    }
}

impl FromStr for SecurityContext {
    type Err = ContextError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_str(s)
    }
}

impl core::ops::Deref for SecurityContext {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        // This is a hack to allow using &SecurityContext where &str is expected
        // In practice, use .to_string() or format!("{}", ctx)
        unsafe { core::mem::transmute(&self.to_string()) }
    }
}

/// Context builder for fluent construction
pub struct ContextBuilder {
    user: Option<String>,
    role: Option<String>,
    type_: Option<String>,
    level: Option<String>,
}

impl ContextBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn user(mut self, user: impl Into<String>) -> Self {
        self.user = Some(user.into());
        self
    }

    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = Some(role.into());
        self
    }

    pub fn type_(mut self, type_: impl Into<String>) -> Self {
        self.type_ = Some(type_.into());
        self
    }

    pub fn level(mut self, level: impl Into<String>) -> Self {
        self.level = Some(level.into());
        self
    }

    pub fn build(self) -> Result<SecurityContext, ContextError> {
        SecurityContext::new(
            self.user.unwrap_or_else(|| "system_u".to_string()),
            self.role.unwrap_or_else(|| "system_r".to_string()),
            self.type_.unwrap_or_else(|| "unconfined_t".to_string()),
            self.level.unwrap_or_else(|| "s0".to_string()),
        )
    }
}

impl Default for ContextBuilder {
    fn default() -> Self {
        Self {
            user: None,
            role: None,
            type_: None,
            level: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_valid_context() {
        let ctx = SecurityContext::from_str("system_u:system_r:init_t:s0").unwrap();
        assert_eq!(ctx.user, "system_u");
        assert_eq!(ctx.role, "system_r");
        assert_eq!(ctx.type_, "init_t");
        assert_eq!(ctx.level, "s0");
    }

    #[test]
    fn test_parse_mcs_context() {
        let ctx = SecurityContext::from_str("system_u:system_r:httpd_t:s0:c10,c20").unwrap();
        assert_eq!(ctx.sensitivity(), 0);
        assert_eq!(ctx.categories(), vec![10, 20]);
    }

    #[test]
    fn test_parse_mls_context() {
        let ctx = SecurityContext::from_str("system_u:system_r:secret_t:s15:c0.c1023").unwrap();
        assert_eq!(ctx.sensitivity(), 15);
        assert_eq!(ctx.categories(), vec![0, 1023]);
    }

    #[test]
    fn test_invalid_format() {
        assert!(SecurityContext::from_str("user:role:type").is_err());
        assert!(SecurityContext::from_str("user:role:type:level:extra").is_err());
    }

    #[test]
    fn test_dominates() {
        let high = SecurityContext::from_str("system_u:system_r:secret_t:s15:c0.c1023").unwrap();
        let low = SecurityContext::from_str("system_u:system_r:secret_t:s10:c0").unwrap();
        assert!(high.dominates(&low));
        assert!(!low.dominates(&high));
    }

    #[test]
    fn test_builder() {
        let ctx = ContextBuilder::new()
            .user("user_u")
            .role("user_r")
            .type_("my_service_t")
            .level("s0:c5")
            .build()
            .unwrap();
        assert_eq!(ctx.user, "user_u");
        assert_eq!(ctx.type_, "my_service_t");
    }

    #[test]
    fn test_predefined_contexts() {
        let kernel = SecurityContext::kernel();
        assert_eq!(kernel.type_, "kernel_t");

        let init = SecurityContext::init();
        assert_eq!(init.type_, "init_t");

        let unconfined = SecurityContext::unconfined();
        assert!(unconfined.is_unconfined());
    }
}