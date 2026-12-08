//! Snap confinement engine - Landlock + seccomp integration.

use std::path::PathBuf;
use portable_core::{Error, Result, SandboxProfile, SandboxInstance, LandlockProfile, SeccompProfile, LandlockRule, LandlockAccess, LandlockRuleType, SeccompRule, SeccompAction};

/// Confinement profile combining Landlock and seccomp
#[derive(Debug, Clone)]
pub struct ConfinementProfile {
    pub name: String,
    pub landlock: LandlockProfile,
    pub seccomp: SeccompProfile,
    pub apparmor: Option<String>,
}

impl ConfinementProfile {
    pub fn new(name: String) -> Self {
        Self {
            name,
            landlock: LandlockProfile::standard(),
            seccomp: SeccompProfile::standard(),
            apparmor: None,
        }
    }

    pub fn strict(name: String) -> Self {
        Self {
            name,
            landlock: LandlockProfile::strict(),
            seccomp: SeccompProfile::strict(),
            apparmor: None,
        }
    }

    pub fn permissive(name: String) -> Self {
        Self {
            name,
            landlock: LandlockProfile::permissive(),
            seccomp: SeccompProfile::permissive(),
            apparmor: None,
        }
    }

    pub fn with_apparmor(mut self, profile: String) -> Self {
        self.apparmor = Some(profile);
        self
    }

    /// Apply this confinement profile
    pub fn apply(&self) -> Result<ConfinementInstance> {
        ConfinementInstance::apply(self)
    }
}

/// Active confinement instance
#[derive(Debug)]
pub struct ConfinementInstance {
    landlock_handle: Option<LandlockHandle>,
    seccomp_handle: Option<SeccompHandle>,
    apparmor_handle: Option<AppArmorHandle>,
}

impl ConfinementInstance {
    fn apply(profile: &ConfinementProfile) -> Result<Self> {
        // Apply Landlock rules
        let landlock_handle = if cfg!(target_os = "linux") {
            Some(LandlockHandle::apply(&profile.landlock)?)
        } else {
            None
        };

        // Apply seccomp filter
        let seccomp_handle = if cfg!(target_os = "linux") {
            Some(SeccompHandle::apply(&profile.seccomp)?)
        } else {
            None
        };

        // Apply AppArmor profile if provided
        let apparmor_handle = if cfg!(target_os = "linux") {
            if let Some(profile) = &profile.apparmor {
                Some(AppArmorHandle::apply(profile)?)
            } else {
                None
            }
        } else {
            None
        };

        Ok(Self {
            landlock_handle,
            seccomp_handle,
            apparmor_handle,
        })
    }

    pub fn is_active(&self) -> bool {
        self.landlock_handle.is_some() || self.seccomp_handle.is_some() || self.apparmor_handle.is_some()
    }
}

/// Confinement engine for managing multiple profiles
pub struct ConfinementEngine {
    profiles: std::collections::HashMap<String, ConfinementProfile>,
    active_instances: std::collections::HashMap<String, ConfinementInstance>,
}

impl ConfinementEngine {
    pub fn new() -> Self {
        Self {
            profiles: std::collections::HashMap::new(),
            active_instances: std::collections::HashMap::new(),
        }
    }

    pub fn register_profile(&mut self, profile: ConfinementProfile) {
        self.profiles.insert(profile.name.clone(), profile);
    }

    pub fn get_profile(&self, name: &str) -> Option<&ConfinementProfile> {
        self.profiles.get(name)
    }

    pub fn apply_profile(&mut self, name: &str) -> Result<&ConfinementInstance> {
        let profile = self.profiles.get(name)
            .ok_or_else(|| Error::NotFound(format!("Confinement profile not found: {}", name)))?;

        let instance = profile.apply()?;
        self.active_instances.insert(name.to_string(), instance);
        Ok(self.active_instances.get(name).unwrap())
    }

    pub fn remove_profile(&mut self, name: &str) -> bool {
        self.active_instances.remove(name).is_some()
    }

    pub fn list_profiles(&self) -> Vec<&str> {
        self.profiles.keys().map(|s| s.as_str()).collect()
    }
}

impl Default for ConfinementEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Landlock handle for applying filesystem rules
struct LandlockHandle {
    rules_fd: i32,
}

impl LandlockHandle {
    fn apply(profile: &LandlockProfile) -> Result<Self> {
        #[cfg(target_os = "linux")]
        {
            use landlock::{Ruleset, RulesetAttr, RulesetCreatedAttr, AccessFs};

            let mut ruleset = Ruleset::default()
                .handle_access(AccessFs::from_bits_truncate(
                    Self::landlock_access_to_bits(profile.default_fs_action)
                ))
                .create()
                .map_err(|e| Error::Internal(format!("Failed to create Landlock ruleset: {}", e)))?;

            // Add path rules
            for rule in &profile.rules {
                let path = std::fs::canonicalize(&rule.path)
                    .map_err(|e| Error::Internal(format!("Failed to canonicalize path: {}", e)))?;

                let access = Self::landlock_access_to_bits(rule.access);
                ruleset.add_rule(landlock::PathBeneath::new(&path, access))
                    .map_err(|e| Error::Internal(format!("Failed to add Landlock rule: {}", e)))?;
            }

            let ruleset_created = ruleset
                .create()
                .map_err(|e| Error::Internal(format!("Failed to apply Landlock ruleset: {}", e)))?;

            Ok(Self {
                rules_fd: ruleset_created.ruleset_fd().as_raw_fd(),
            })
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(Self { rules_fd: -1 })
        }
    }

    fn landlock_access_to_bits(access: LandlockAccess) -> u64 {
        match access {
            LandlockAccess::Read => landlock::AccessFs::READ.bits(),
            LandlockAccess::Write => landlock::AccessFs::WRITE.bits(),
            LandlockAccess::ReadWrite => landlock::AccessFs::READ.bits() | landlock::AccessFs::WRITE.bits(),
            LandlockAccess::Execute => landlock::AccessFs::EXECUTE.bits(),
            LandlockAccess::All => landlock::AccessFs::all().bits(),
        }
    }
}

/// Seccomp handle for applying syscall filters
struct SeccompHandle {
    filter_fd: i32,
}

impl SeccompHandle {
    fn apply(profile: &SeccompProfile) -> Result<Self> {
        #[cfg(target_os = "linux")]
        {
            use seccomp::{SeccompFilter, SeccompAction};

            let mut filter = SeccompFilter::new(
                Self::seccomp_action_to_action(profile.default_action)
            ).map_err(|e| Error::Internal(format!("Failed to create seccomp filter: {}", e)))?;

            for rule in &profile.rules {
                let action = Self::seccomp_action_to_action(rule.action);
                let syscall_nr = Self::syscall_name_to_number(&rule.syscall)
                    .ok_or_else(|| Error::Internal(format!("Unknown syscall: {}", rule.syscall)))?;

                filter.add_rule(syscall_nr, action)
                    .map_err(|e| Error::Internal(format!("Failed to add seccomp rule: {}", e)))?;
            }

            filter.load()
                .map_err(|e| Error::Internal(format!("Failed to load seccomp filter: {}", e)))?;

            Ok(Self { filter_fd: -1 }) // Filter is loaded into kernel
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(Self { filter_fd: -1 })
        }
    }

    fn seccomp_action_to_action(action: SeccompAction) -> seccomp::SeccompAction {
        match action {
            SeccompAction::Allow => seccomp::SeccompAction::Allow,
            SeccompAction::Log => seccomp::SeccompAction::Log,
            SeccompAction::Kill => seccomp::SeccompAction::Kill,
            SeccompAction::Trap => seccomp::SeccompAction::Trap,
            SeccompAction::Errno(e) => seccomp::SeccompAction::Errno(e as i32),
        }
    }

    fn syscall_name_to_number(name: &str) -> Option<i32> {
        // This would use libc::syscall numbers
        // For now, return some common ones
        match name {
            "read" => Some(0),
            "write" => Some(1),
            "open" => Some(2),
            "close" => Some(3),
            "exit" => Some(60),
            "exit_group" => Some(231),
            "brk" => Some(12),
            "mmap" => Some(9),
            "munmap" => Some(11),
            "rt_sigaction" => Some(13),
            "rt_sigprocmask" => Some(14),
            "getpid" => Some(39),
            "getuid" => Some(102),
            "getgid" => Some(104),
            "geteuid" => Some(107),
            "getegid" => Some(108),
            "openat" => Some(257),
            "stat" => Some(4),
            "fstat" => Some(5),
            "lstat" => Some(6),
            "access" => Some(21),
            "chmod" => Some(90),
            "chown" => Some(92),
            "mkdir" => Some(83),
            "rmdir" => Some(84),
            "unlink" => Some(87),
            "rename" => Some(82),
            "link" => Some(86),
            "symlink" => Some(88),
            "readlink" => Some(89),
            "getdents" => Some(78),
            "getdents64" => Some(217),
            "mprotect" => Some(10),
            "madvise" => Some(28),
            "msync" => Some(26),
            "clock_gettime" => Some(228),
            "nanosleep" => Some(35),
            "fork" => Some(57),
            "clone" => Some(56),
            "execve" => Some(59),
            "wait4" => Some(61),
            "kill" => Some(62),
            "tgkill" => Some(234),
            "set_tid_address" => Some(218),
            "futex" => Some(202),
            "sched_yield" => Some(24),
            "socket" => Some(41),
            "connect" => Some(42),
            "accept" => Some(43),
            "bind" => Some(49),
            "listen" => Some(50),
            "sendto" => Some(44),
            "recvfrom" => Some(45),
            "setsockopt" => Some(54),
            "getsockopt" => Some(55),
            "poll" => Some(7),
            "epoll_create1" => Some(291),
            "epoll_ctl" => Some(233),
            "epoll_wait" => Some(232),
            _ => None,
        }
    }
}

/// AppArmor handle for applying profiles
struct AppArmorHandle {
    profile_name: String,
}

impl AppArmorHandle {
    fn apply(profile_content: &str) -> Result<Self> {
        #[cfg(target_os = "linux")]
        {
            // Write profile to /etc/apparmor.d/
            let profile_name = format!("portable-snap-{}", uuid::Uuid::new_v4().simple());
            let profile_path = format!("/etc/apparmor.d/{}", profile_name);
            
            std::fs::write(&profile_path, profile_content)
                .map_err(|e| Error::Internal(format!("Failed to write AppArmor profile: {}", e)))?;

            // Load profile using apparmor_parser
            let output = Command::new("apparmor_parser")
                .args(["-r", &profile_path])
                .output()
                .map_err(|e| Error::Internal(format!("Failed to run apparmor_parser: {}", e)))?;

            if !output.status.success() {
                return Err(Error::Internal(format!("AppArmor profile load failed: {}", String::from_utf8_lossy(&output.stderr))));
            }

            Ok(Self { profile_name })
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(Self { profile_name: String::new() })
        }
    }
}

impl Drop for AppArmorHandle {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        {
            let _ = Command::new("apparmor_parser")
                .args(["-R", &format!("/etc/apparmor.d/{}", self.profile_name)])
                .output();
        }
    }
}

use std::process::Command;
use uuid::Uuid;