//! Seccomp integration for syscall filtering.

use std::process::Command;
use portable_core::{Error, Result, SeccompProfile, SeccompRule, SeccompAction, SeccompArg, SeccompArgOp};

/// Seccomp sandbox
pub struct SeccompSandbox;

impl SeccompSandbox {
    pub fn new() -> Self {
        Self
    }

    /// Check if seccomp is available
    pub fn is_available() -> bool {
        #[cfg(target_os = "linux")]
        {
            // Check if seccomp is supported
            std::path::Path::new("/proc/self/status").exists()
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }

    /// Apply seccomp profile to current process
    pub fn apply_profile(&self, profile: &SeccompProfile) -> Result<SeccompHandle> {
        #[cfg(target_os = "linux")]
        {
            use seccomp::{SeccompFilter, SeccompAction as LibSeccompAction};

            // Create filter with default action
            let default_action = Self::seccomp_action_to_lib(profile.default_action);
            let mut filter = SeccompFilter::new(default_action)
                .map_err(|e| Error::Internal(format!("Failed to create seccomp filter: {}", e)))?;

            // Add rules
            for rule in &profile.rules {
                let action = Self::seccomp_action_to_lib(rule.action);
                let syscall_nr = Self::syscall_name_to_number(&rule.syscall)
                    .ok_or_else(|| Error::Internal(format!("Unknown syscall: {}", rule.syscall)))?;

                if rule.args.is_empty() {
                    // Simple rule
                    filter.add_rule(syscall_nr, action)
                        .map_err(|e| Error::Internal(format!("Failed to add seccomp rule: {}", e)))?;
                } else {
                    // Rule with argument filters
                    let mut rule_builder = filter.add_rule_conditional(syscall_nr, action)
                        .map_err(|e| Error::Internal(format!("Failed to create conditional rule: {}", e)))?;
                    
                    for arg in &rule.args {
                        let op = Self::seccomp_arg_op_to_lib(arg.op);
                        rule_builder = rule_builder.add_condition(arg.index, op, arg.value, arg.mask.unwrap_or(0))
                            .map_err(|e| Error::Internal(format!("Failed to add condition: {}", e)))?;
                    }
                }
            }

            // Load filter
            filter.load()
                .map_err(|e| Error::Internal(format!("Failed to load seccomp filter: {}", e)))?;

            Ok(SeccompHandle { filter_loaded: true })
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(SeccompHandle { filter_loaded: false })
        }
    }

    /// Apply seccomp profile to command
    pub fn apply_to_command(&self, profile: &SeccompProfile, command: &mut Command) -> Result<()> {
        // Seccomp is applied to the current process and inherited by children
        // We can set an environment variable for a wrapper to apply
        command.env("SECCOMP_PROFILE", serde_json::to_string(profile).unwrap_or_default());
        Ok(())
    }

    /// Apply profile to current process (for use in application startup)
    pub fn apply_current(&self, profile: &SeccompProfile) -> Result<SeccompHandle> {
        self.apply_profile(profile)
    }

    fn seccomp_action_to_lib(action: SeccompAction) -> seccomp::SeccompAction {
        match action {
            SeccompAction::Allow => seccomp::SeccompAction::Allow,
            SeccompAction::Log => seccomp::SeccompAction::Log,
            SeccompAction::Kill => seccomp::SeccompAction::Kill,
            SeccompAction::Trap => seccomp::SeccompAction::Trap,
            SeccompAction::Errno(e) => seccomp::SeccompAction::Errno(e as i32),
        }
    }

    fn seccomp_arg_op_to_lib(op: SeccompArgOp) -> seccomp::CompareOp {
        match op {
            SeccompArgOp::Eq => seccomp::CompareOp::Eq,
            SeccompArgOp::Ne => seccomp::CompareOp::Ne,
            SeccompArgOp::Lt => seccomp::CompareOp::Lt,
            SeccompArgOp::Le => seccomp::CompareOp::Le,
            SeccompArgOp::Gt => seccomp::CompareOp::Gt,
            SeccompArgOp::Ge => seccomp::CompareOp::Ge,
            SeccompArgOp::MaskedEq => seccomp::CompareOp::MaskedEq,
        }
    }

    fn syscall_name_to_number(name: &str) -> Option<i32> {
        // Common syscall numbers for x86_64
        match name {
            "read" => Some(0),
            "write" => Some(1),
            "open" => Some(2),
            "close" => Some(3),
            "stat" => Some(4),
            "fstat" => Some(5),
            "lstat" => Some(6),
            "poll" => Some(7),
            "lseek" => Some(8),
            "mmap" => Some(9),
            "mprotect" => Some(10),
            "munmap" => Some(11),
            "brk" => Some(12),
            "rt_sigaction" => Some(13),
            "rt_sigprocmask" => Some(14),
            "rt_sigreturn" => Some(15),
            "ioctl" => Some(16),
            "pread64" => Some(17),
            "pwrite64" => Some(18),
            "readv" => Some(19),
            "writev" => Some(20),
            "access" => Some(21),
            "pipe" => Some(22),
            "select" => Some(23),
            "sched_yield" => Some(24),
            "mremap" => Some(25),
            "msync" => Some(26),
            "mincore" => Some(27),
            "madvise" => Some(28),
            "shmget" => Some(29),
            "shmat" => Some(30),
            "shmctl" => Some(31),
            "dup" => Some(32),
            "dup2" => Some(33),
            "pause" => Some(34),
            "nanosleep" => Some(35),
            "getitimer" => Some(36),
            "alarm" => Some(37),
            "setitimer" => Some(38),
            "getpid" => Some(39),
            "sendfile" => Some(40),
            "socket" => Some(41),
            "connect" => Some(42),
            "accept" => Some(43),
            "sendto" => Some(44),
            "recvfrom" => Some(45),
            "sendmsg" => Some(46),
            "recvmsg" => Some(47),
            "shutdown" => Some(48),
            "bind" => Some(49),
            "listen" => Some(50),
            "getsockname" => Some(51),
            "getpeername" => Some(52),
            "socketpair" => Some(53),
            "setsockopt" => Some(54),
            "getsockopt" => Some(55),
            "clone" => Some(56),
            "fork" => Some(57),
            "vfork" => Some(58),
            "execve" => Some(59),
            "exit" => Some(60),
            "wait4" => Some(61),
            "kill" => Some(62),
            "uname" => Some(63),
            "semget" => Some(64),
            "semop" => Some(65),
            "semctl" => Some(66),
            "shmdt" => Some(67),
            "msgget" => Some(68),
            "msgsnd" => Some(69),
            "msgrcv" => Some(70),
            "msgctl" => Some(71),
            "fcntl" => Some(72),
            "flock" => Some(73),
            "fsync" => Some(74),
            "fdatasync" => Some(75),
            "truncate" => Some(76),
            "ftruncate" => Some(77),
            "getdents" => Some(78),
            "getcwd" => Some(79),
            "chdir" => Some(80),
            "fchdir" => Some(81),
            "rename" => Some(82),
            "mkdir" => Some(83),
            "rmdir" => Some(84),
            "creat" => Some(85),
            "link" => Some(86),
            "unlink" => Some(87),
            "symlink" => Some(88),
            "readlink" => Some(89),
            "chmod" => Some(90),
            "fchmod" => Some(91),
            "chown" => Some(92),
            "fchown" => Some(93),
            "lchown" => Some(94),
            "umask" => Some(95),
            "gettimeofday" => Some(96),
            "getrlimit" => Some(97),
            "getrusage" => Some(98),
            "sysinfo" => Some(99),
            "times" => Some(100),
            "ptrace" => Some(101),
            "getuid" => Some(102),
            "syslog" => Some(103),
            "getgid" => Some(104),
            "setuid" => Some(105),
            "setgid" => Some(106),
            "geteuid" => Some(107),
            "getegid" => Some(108),
            "setpgid" => Some(109),
            "getppid" => Some(110),
            "getpgrp" => Some(111),
            "setsid" => Some(112),
            "setreuid" => Some(113),
            "setregid" => Some(114),
            "getgroups" => Some(115),
            "setgroups" => Some(116),
            "setresuid" => Some(117),
            "getresuid" => Some(118),
            "setresgid" => Some(119),
            "getresgid" => Some(120),
            "getpgid" => Some(121),
            "setfsuid" => Some(122),
            "setfsgid" => Some(123),
            "getsid" => Some(124),
            "capget" => Some(125),
            "capset" => Some(126),
            "rt_sigpending" => Some(127),
            "rt_sigtimedwait" => Some(128),
            "rt_sigqueueinfo" => Some(129),
            "rt_sigsuspend" => Some(130),
            "sigaltstack" => Some(131),
            "utime" => Some(132),
            "mknod" => Some(133),
            "uselib" => Some(134),
            "personality" => Some(135),
            "ustat" => Some(136),
            "statfs" => Some(137),
            "fstatfs" => Some(138),
            "sysfs" => Some(139),
            "getpriority" => Some(140),
            "setpriority" => Some(141),
            "sched_setparam" => Some(142),
            "sched_getparam" => Some(143),
            "sched_setscheduler" => Some(144),
            "sched_getscheduler" => Some(145),
            "sched_get_priority_max" => Some(146),
            "sched_get_priority_min" => Some(147),
            "sched_rr_get_interval" => Some(148),
            "mlock" => Some(149),
            "munlock" => Some(150),
            "mlockall" => Some(151),
            "munlockall" => Some(152),
            "vhangup" => Some(153),
            "modify_ldt" => Some(154),
            "pivot_root" => Some(155),
            "_sysctl" => Some(156),
            "prctl" => Some(157),
            "arch_prctl" => Some(158),
            "adjtimex" => Some(159),
            "setrlimit" => Some(160),
            "chroot" => Some(161),
            "sync" => Some(162),
            "acct" => Some(163),
            "settimeofday" => Some(164),
            "mount" => Some(165),
            "umount2" => Some(166),
            "swapon" => Some(167),
            "swapoff" => Some(168),
            "reboot" => Some(169),
            "sethostname" => Some(170),
            "setdomainname" => Some(171),
            "iopl" => Some(172),
            "ioperm" => Some(173),
            "create_module" => Some(174),
            "init_module" => Some(175),
            "delete_module" => Some(176),
            "get_kernel_syms" => Some(177),
            "query_module" => Some(178),
            "quotactl" => Some(179),
            "nfsservctl" => Some(180),
            "getpmsg" => Some(181),
            "putpmsg" => Some(182),
            "afs_syscall" => Some(183),
            "tuxcall" => Some(184),
            "security" => Some(185),
            "gettid" => Some(186),
            "readahead" => Some(187),
            "setxattr" => Some(188),
            "lsetxattr" => Some(189),
            "fsetxattr" => Some(190),
            "getxattr" => Some(191),
            "lgetxattr" => Some(192),
            "fgetxattr" => Some(193),
            "listxattr" => Some(194),
            "llistxattr" => Some(195),
            "flistxattr" => Some(196),
            "removexattr" => Some(197),
            "lremovexattr" => Some(198),
            "fremovexattr" => Some(199),
            "tkill" => Some(200),
            "time" => Some(201),
            "futex" => Some(202),
            "sched_setaffinity" => Some(203),
            "sched_getaffinity" => Some(204),
            "set_thread_area" => Some(205),
            "io_setup" => Some(206),
            "io_destroy" => Some(207),
            "io_getevents" => Some(208),
            "io_submit" => Some(209),
            "io_cancel" => Some(210),
            "get_thread_area" => Some(211),
            "lookup_dcookie" => Some(212),
            "epoll_create" => Some(213),
            "epoll_ctl_old" => Some(214),
            "epoll_wait_old" => Some(215),
            "remap_file_pages" => Some(216),
            "getdents64" => Some(217),
            "set_tid_address" => Some(218),
            "restart_syscall" => Some(219),
            "semtimedop" => Some(220),
            "fadvise64" => Some(221),
            "timer_create" => Some(222),
            "timer_settime" => Some(223),
            "timer_gettime" => Some(224),
            "timer_getoverrun" => Some(225),
            "timer_delete" => Some(226),
            "clock_settime" => Some(227),
            "clock_gettime" => Some(228),
            "clock_getres" => Some(229),
            "clock_nanosleep" => Some(230),
            "exit_group" => Some(231),
            "epoll_wait" => Some(232),
            "epoll_ctl" => Some(233),
            "tgkill" => Some(234),
            "utimes" => Some(235),
            "vserver" => Some(236),
            "mbind" => Some(237),
            "set_mempolicy" => Some(238),
            "get_mempolicy" => Some(239),
            "mq_open" => Some(240),
            "mq_unlink" => Some(241),
            "mq_timedsend" => Some(242),
            "mq_timedreceive" => Some(243),
            "mq_notify" => Some(244),
            "mq_getattr" => Some(245),
            "mq_setattr" => Some(246),
            "kexec_load" => Some(247),
            "waitid" => Some(248),
            "add_key" => Some(249),
            "request_key" => Some(250),
            "keyctl" => Some(251),
            "ioprio_set" => Some(252),
            "ioprio_get" => Some(253),
            "inotify_init" => Some(254),
            "inotify_add_watch" => Some(255),
            "inotify_rm_watch" => Some(256),
            "migrate_pages" => Some(257),
            "openat" => Some(258),
            "mkdirat" => Some(259),
            "mknodat" => Some(260),
            "fchownat" => Some(261),
            "futimesat" => Some(262),
            "newfstatat" => Some(263),
            "unlinkat" => Some(264),
            "renameat" => Some(265),
            "linkat" => Some(266),
            "symlinkat" => Some(267),
            "readlinkat" => Some(268),
            "fchmodat" => Some(269),
            "faccessat" => Some(270),
            "pselect6" => Some(271),
            "ppoll" => Some(272),
            "unshare" => Some(273),
            "set_robust_list" => Some(274),
            "get_robust_list" => Some(275),
            "splice" => Some(276),
            "tee" => Some(277),
            "sync_file_range" => Some(278),
            "vmsplice" => Some(279),
            "move_pages" => Some(280),
            "utimensat" => Some(281),
            "epoll_create1" => Some(282),
            "dup3" => Some(283),
            "pipe2" => Some(284),
            "inotify_init1" => Some(285),
            "preadv" => Some(286),
            "pwritev" => Some(287),
            "rt_tgsigqueueinfo" => Some(288),
            "perf_event_open" => Some(289),
            "recvmmsg" => Some(290),
            "fanotify_init" => Some(291),
            "fanotify_mark" => Some(292),
            "prlimit64" => Some(293),
            "name_to_handle_at" => Some(294),
            "open_by_handle_at" => Some(295),
            "clock_adjtime" => Some(296),
            "syncfs" => Some(297),
            "sendmmsg" => Some(298),
            "setns" => Some(299),
            "getcpu" => Some(300),
            "process_vm_readv" => Some(301),
            "process_vm_writev" => Some(302),
            "kcmp" => Some(303),
            "finit_module" => Some(304),
            "sched_setattr" => Some(305),
            "sched_getattr" => Some(306),
            "renameat2" => Some(307),
            "seccomp" => Some(308),
            "getrandom" => Some(309),
            "memfd_create" => Some(310),
            "kexec_file_load" => Some(311),
            "bpf" => Some(312),
            "execveat" => Some(313),
            "userfaultfd" => Some(314),
            "membarrier" => Some(315),
            "mlock2" => Some(316),
            "copy_file_range" => Some(317),
            "preadv2" => Some(318),
            "pwritev2" => Some(319),
            "pkey_malloc" => Some(320),
            "pkey_free" => Some(321),
            "statx" => Some(322),
            "io_pgetevents" => Some(323),
            "rseq" => Some(324),
            "kexec_load_file" => Some(325),
            "pidfd_send_signal" => Some(326),
            "io_uring_setup" => Some(327),
            "io_uring_enter" => Some(328),
            "io_uring_register" => Some(329),
            "open_tree" => Some(330),
            "move_mount" => Some(331),
            "fsopen" => Some(332),
            "fsconfig" => Some(333),
            "fsmount" => Some(334),
            "fspick" => Some(335),
            "pidfd_open" => Some(336),
            "clone3" => Some(337),
            "close_range" => Some(338),
            "openat2" => Some(339),
            "pidfd_getfd" => Some(340),
            "faccessat2" => Some(341),
            "process_madvise" => Some(342),
            "epoll_pwait2" => Some(343),
            "mount_setattr" => Some(344),
            "quotactl_fd" => Some(345),
            "landlock_create_ruleset" => Some(346),
            "landlock_add_rule" => Some(347),
            "landlock_restrict_self" => Some(348),
            "memfd_secret" => Some(349),
            "process_mrelease" => Some(350),
            "futex_waitv" => Some(351),
            "set_mempolicy_home_node" => Some(352),
            "cachestat" => Some(353),
            "fchmodat2" => Some(354),
            "mmap2" => Some(355),
            "open" => Some(356),
            "creat" => Some(357),
            "link" => Some(358),
            "unlink" => Some(359),
            "symlink" => Some(360),
            "mkdir" => Some(361),
            "rmdir" => Some(362),
            "chmod" => Some(363),
            "chown" => Some(364),
            "lchown" => Some(365),
            "utimes" => Some(366),
            "utimensat" => Some(367),
            "futimesat" => Some(368),
            "fstatat" => Some(369),
            "unlinkat" => Some(370),
            "renameat" => Some(371),
            "linkat" => Some(372),
            "symlinkat" => Some(373),
            "readlinkat" => Some(374),
            "fchmodat" => Some(375),
            "faccessat" => Some(376),
            "pselect6" => Some(377),
            "ppoll" => Some(378),
            "unshare" => Some(379),
            "set_robust_list" => Some(380),
            "get_robust_list" => Some(381),
            "splice" => Some(382),
            "tee" => Some(383),
            "sync_file_range" => Some(384),
            "vmsplice" => Some(385),
            "move_pages" => Some(386),
            "utimensat" => Some(387),
            "epoll_create1" => Some(388),
            "dup3" => Some(389),
            "pipe2" => Some(390),
            "inotify_init1" => Some(391),
            "preadv" => Some(392),
            "pwritev" => Some(393),
            "rt_tgsigqueueinfo" => Some(394),
            "perf_event_open" => Some(395),
            "recvmmsg" => Some(396),
            "fanotify_init" => Some(397),
            "fanotify_mark" => Some(398),
            "prlimit64" => Some(399),
            "name_to_handle_at" => Some(400),
            "open_by_handle_at" => Some(401),
            "clock_adjtime" => Some(402),
            "syncfs" => Some(403),
            "sendmmsg" => Some(404),
            "setns" => Some(405),
            "getcpu" => Some(406),
            "process_vm_readv" => Some(407),
            "process_vm_writev" => Some(408),
            "kcmp" => Some(409),
            "finit_module" => Some(410),
            "sched_setattr" => Some(411),
            "sched_getattr" => Some(412),
            "renameat2" => Some(413),
            "seccomp" => Some(414),
            "getrandom" => Some(415),
            "memfd_create" => Some(416),
            "kexec_file_load" => Some(417),
            "bpf" => Some(418),
            "execveat" => Some(419),
            "userfaultfd" => Some(420),
            "membarrier" => Some(421),
            "mlock2" => Some(422),
            "copy_file_range" => Some(423),
            "preadv2" => Some(424),
            "pwritev2" => Some(425),
            "pkey_malloc" => Some(426),
            "pkey_free" => Some(427),
            "statx" => Some(428),
            "io_pgetevents" => Some(429),
            "rseq" => Some(430),
            _ => None,
        }
    }
}

/// Seccomp handle
#[derive(Debug, Clone)]
pub struct SeccompHandle {
    pub filter_loaded: bool,
}

impl SeccompHandle {
    /// Check if filter is loaded
    pub fn is_loaded(&self) -> bool {
        self.filter_loaded
    }
}

/// Seccomp rule builder
pub struct SeccompRuleBuilder {
    rules: Vec<SeccompRule>,
    default_action: SeccompAction,
}

impl SeccompRuleBuilder {
    pub fn new() -> Self {
        Self {
            rules: Vec::new(),
            default_action: SeccompAction::Kill,
        }
    }

    pub fn default_action(mut self, action: SeccompAction) -> Self {
        self.default_action = action;
        self
    }

    pub fn allow(mut self, syscall: &str) -> Self {
        self.rules.push(SeccompRule {
            syscall: syscall.to_string(),
            action: SeccompAction::Allow,
            args: Vec::new(),
        });
        self
    }

    pub fn deny(mut self, syscall: &str) -> Self {
        self.rules.push(SeccompRule {
            syscall: syscall.to_string(),
            action: SeccompAction::Kill,
            args: Vec::new(),
        });
        self
    }

    pub fn log(mut self, syscall: &str) -> Self {
        self.rules.push(SeccompRule {
            syscall: syscall.to_string(),
            action: SeccompAction::Log,
            args: Vec::new(),
        });
        self
    }

    pub fn allow_with_args(mut self, syscall: &str, args: Vec<SeccompArg>) -> Self {
        self.rules.push(SeccompRule {
            syscall: syscall.to_string(),
            action: SeccompAction::Allow,
            args,
        });
        self
    }

    pub fn build(self) -> SeccompProfile {
        SeccompProfile {
            default_action: self.default_action,
            rules: self.rules,
            arch_rules: std::collections::HashMap::new(),
        }
    }
}

impl Default for SeccompRuleBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Predefined seccomp profiles
pub mod presets {
    use super::{SeccompProfile, SeccompRuleBuilder, SeccompAction, SeccompArg, SeccompArgOp};

    /// Strict profile - only allow essential syscalls
    pub fn strict() -> SeccompProfile {
        SeccompRuleBuilder::new()
            .default_action(SeccompAction::Kill)
            .allow("read")
            .allow("write")
            .allow("open")
            .allow("close")
            .allow("exit")
            .allow("exit_group")
            .allow("brk")
            .allow("mmap")
            .allow("munmap")
            .allow("rt_sigaction")
            .allow("rt_sigprocmask")
            .allow("getpid")
            .allow("getuid")
            .allow("getgid")
            .allow("geteuid")
            .allow("getegid")
            .build()
    }

    /// Standard profile - allow common desktop app syscalls
    pub fn standard() -> SeccompProfile {
        let mut profile = strict();
        profile.default_action = SeccompAction::Log;
        profile.rules.extend(vec![
            SeccompRuleBuilder::new().allow("openat").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("stat").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("fstat").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("lstat").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("access").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("chmod").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("chown").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("mkdir").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("rmdir").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("unlink").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("rename").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("link").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("symlink").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("readlink").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("getdents").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("getdents64").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("mprotect").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("madvise").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("msync").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("clock_gettime").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("nanosleep").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("fork").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("clone").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("execve").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("wait4").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("kill").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("tgkill").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("set_tid_address").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("futex").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("sched_yield").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("socket").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("connect").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("accept").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("bind").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("listen").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("sendto").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("recvfrom").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("setsockopt").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("getsockopt").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("poll").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("epoll_create1").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("epoll_ctl").build().rules.into_iter().next().unwrap(),
            SeccompRuleBuilder::new().allow("epoll_wait").build().rules.into_iter().next().unwrap(),
        ]);
        profile
    }

    /// Permissive profile - allow all, log dangerous
    pub fn permissive() -> SeccompProfile {
        SeccompRuleBuilder::new()
            .default_action(SeccompAction::Allow)
            .log("ptrace")
            .log("process_vm_readv")
            .log("process_vm_writev")
            .log("kcmp")
            .log("bpf")
            .build()
    }

    /// Network-only profile
    pub fn network_only() -> SeccompProfile {
        SeccompRuleBuilder::new()
            .default_action(SeccompAction::Kill)
            .allow("socket")
            .allow("connect")
            .allow("accept")
            .allow("bind")
            .allow("listen")
            .allow("sendto")
            .allow("recvfrom")
            .allow("setsockopt")
            .allow("getsockopt")
            .allow("poll")
            .allow("epoll_create1")
            .allow("epoll_ctl")
            .allow("epoll_wait")
            // Also need basic execution syscalls
            .allow("read")
            .allow("write")
            .allow("open")
            .allow("close")
            .allow("exit")
            .allow("exit_group")
            .allow("brk")
            .allow("mmap")
            .allow("munmap")
            .allow("rt_sigaction")
            .allow("rt_sigprocmask")
            .allow("getpid")
            .allow("getuid")
            .allow("getgid")
            .allow("geteuid")
            .allow("getegid")
            .build()
    }
}