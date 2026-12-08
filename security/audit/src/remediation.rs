//! Remediation suggestions for security findings

use crate::common::*;
use std::collections::HashMap;
use once_cell::sync::Lazy;

/// Remediation database mapping check IDs to remediation steps
pub struct RemediationDatabase {
    remediations: HashMap<String, Remediation>,
}

impl RemediationDatabase {
    pub fn new() -> Self {
        let mut db = Self {
            remediations: HashMap::new(),
        };
        db.populate();
        db
    }
    
    fn populate(&mut self) {
        // Kernel remediations
        self.add_remediation("KERNEL-HARDENED-USERCOPY", Remediation {
            summary: "Enable CONFIG_HARDENED_USERCOPY in kernel configuration".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Edit kernel configuration".to_string(),
                    command: Some("make menuconfig".to_string()),
                    config_change: Some(ConfigChange {
                        file: ".config".to_string(),
                        key: "CONFIG_HARDENED_USERCOPY".to_string(),
                        value: "y".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("grep CONFIG_HARDENED_USERCOPY .config".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "Rebuild and install kernel".to_string(),
                    command: Some("make -j$(nproc) && make modules_install install".to_string()),
                    config_change: None,
                    verification: Some("grep -i hardened /proc/cmdline".to_string()),
                },
            ],
            references: vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardened-usercopy.html".to_string()],
            effort: RemediationEffort::Medium,
            risk: RemediationRisk::Low,
            automatable: true,
            script: Some(r#"#!/bin/bash
# Enable hardened usercopy
sed -i 's/# CONFIG_HARDENED_USERCOPY is not set/CONFIG_HARDENED_USERCOPY=y/' .config
make olddefconfig
"#.to_string()),
        });
        
        self.add_remediation("KERNEL-KPTI", Remediation {
            summary: "Enable Kernel Page Table Isolation (KPTI) for Meltdown mitigation".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Enable CONFIG_PAGE_TABLE_ISOLATION in kernel config".to_string(),
                    command: Some("scripts/config --enable PAGE_TABLE_ISOLATION".to_string()),
                    config_change: Some(ConfigChange {
                        file: ".config".to_string(),
                        key: "CONFIG_PAGE_TABLE_ISOLATION".to_string(),
                        value: "y".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("grep PAGE_TABLE_ISOLATION .config".to_string()),
                },
            ],
            references: vec!["https://www.kernel.org/doc/html/latest/admin-guide/kpti.html".to_string()],
            effort: RemediationEffort::Medium,
            risk: RemediationRisk::Low,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("KERNEL-LOCKDOWN", Remediation {
            summary: "Enable kernel lockdown mode".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Enable CONFIG_LOCK_DOWN_KERNEL and set default mode".to_string(),
                    command: Some("scripts/config --enable LOCK_DOWN_KERNEL --set-val DEFAULT_LOCKDOWN 1".to_string()),
                    config_change: Some(ConfigChange {
                        file: ".config".to_string(),
                        key: "CONFIG_LOCK_DOWN_KERNEL".to_string(),
                        value: "y".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("cat /sys/kernel/security/lockdown".to_string()),
                },
            ],
            references: vec!["https://www.kernel.org/doc/html/latest/admin-guide/LSM/lockdown.html".to_string()],
            effort: RemediationEffort::Medium,
            risk: RemediationRisk::Medium,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("KERNEL-MODULE-SIGNING", Remediation {
            summary: "Enable and enforce kernel module signing".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Generate signing key".to_string(),
                    command: Some("openssl req -new -x509 -newkey rsa:2048 -keyout MOK.priv -outform DER -out MOK.der -nodes -days 36500 -subj '/CN=Kernel Module Signing/'".to_string()),
                    config_change: None,
                    verification: Some("ls -la MOK.priv MOK.der".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "Enable module signing in kernel config".to_string(),
                    command: Some("scripts/config --enable MODULE_SIG --enable MODULE_SIG_FORCE --enable MODULE_SIG_SHA512 --enable MODULE_SIG_ALL".to_string()),
                    config_change: Some(ConfigChange {
                        file: ".config".to_string(),
                        key: "CONFIG_MODULE_SIG".to_string(),
                        value: "y".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("grep MODULE_SIG .config".to_string()),
                },
                RemediationStep {
                    order: 3,
                    description: "Configure signing key in kernel config".to_string(),
                    command: Some("scripts/config --set-str MODULE_SIG_KEY \"MOK.priv\" --set-str MODULE_SIG_HASH \"sha512\"".to_string()),
                    config_change: Some(ConfigChange {
                        file: ".config".to_string(),
                        key: "CONFIG_MODULE_SIG_KEY".to_string(),
                        value: "MOK.priv".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: None,
                },
            ],
            references: vec![],
            effort: RemediationEffort::High,
            risk: RemediationRisk::Low,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("KERNEL-STRICT-DEVMEM", Remediation {
            summary: "Enable CONFIG_STRICT_DEVMEM to restrict /dev/mem access".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Enable STRICT_DEVMEM in kernel config".to_string(),
                    command: Some("scripts/config --enable STRICT_DEVMEM".to_string()),
                    config_change: Some(ConfigChange {
                        file: ".config".to_string(),
                        key: "CONFIG_STRICT_DEVMEM".to_string(),
                        value: "y".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("grep STRICT_DEVMEM .config".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::Low,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("KERNEL-SETUID-DUMPABLE", Remediation {
            summary: "Restrict suid_dumpable to prevent sensitive data in core dumps".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Set suid_dumpable to 0 (disabled) or 2 (safe)".to_string(),
                    command: Some("sysctl -w fs.suid_dumpable=0".to_string()),
                    config_change: Some(ConfigChange {
                        file: "/etc/sysctl.d/99-security.conf".to_string(),
                        key: "fs.suid_dumpable".to_string(),
                        value: "0".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("sysctl fs.suid_dumpable".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Trivial,
            risk: RemediationRisk::None,
            automatable: true,
            script: Some("echo 'fs.suid_dumpable = 0' >> /etc/sysctl.d/99-security.conf\nsysctl -p /etc/sysctl.d/99-security.conf".to_string()),
        });
        
        self.add_remediation("KERNEL-UNPRIV-BPF", Remediation {
            summary: "Disable unprivileged BPF".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Disable unprivileged BPF via sysctl".to_string(),
                    command: Some("sysctl -w kernel.unprivileged_bpf_disabled=1".to_string()),
                    config_change: Some(ConfigChange {
                        file: "/etc/sysctl.d/99-security.conf".to_string(),
                        key: "kernel.unprivileged_bpf_disabled".to_string(),
                        value: "1".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("sysctl kernel.unprivileged_bpf_disabled".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Trivial,
            risk: RemediationRisk::Low,
            automatable: true,
            script: Some("echo 'kernel.unprivileged_bpf_disabled = 1' >> /etc/sysctl.d/99-security.conf".to_string()),
        });
        
        self.add_remediation("KERNEL-UNPRIV-USERNS", Remediation {
            summary: "Restrict unprivileged user namespaces".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Disable unprivileged user namespace clone".to_string(),
                    command: Some("sysctl -w kernel.unprivileged_userns_clone=0".to_string()),
                    config_change: Some(ConfigChange {
                        file: "/etc/sysctl.d/99-security.conf".to_string(),
                        key: "kernel.unprivileged_userns_clone".to_string(),
                        value: "0".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("sysctl kernel.unprivileged_userns_clone".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Trivial,
            risk: RemediationRisk::Low,
            automatable: true,
            script: Some("echo 'kernel.unprivileged_userns_clone = 0' >> /etc/sysctl.d/99-security.conf".to_string()),
        });
        
        self.add_remediation("KERNEL-SYSCTL-HARDENING", Remediation {
            summary: "Apply kernel sysctl hardening parameters".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Create sysctl hardening configuration".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "/etc/sysctl.d/99-security.conf".to_string(),
                        key: "kernel.yama.ptrace_scope".to_string(),
                        value: "1".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("sysctl -p /etc/sysctl.d/99-security.conf".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::Low,
            automatable: true,
            script: Some(r#"cat > /etc/sysctl.d/99-security.conf << 'EOF'
# Kernel hardening
kernel.yama.ptrace_scope = 1
kernel.kexec_load_disabled = 1
kernel.sysrq = 0
kernel.unprivileged_bpf_disabled = 1
vm.mmap_min_addr = 65536
fs.protected_hardlinks = 1
fs.protected_symlinks = 1
fs.protected_fifos = 2
fs.protected_regular = 2
net.core.bpf_jit_harden = 1
net.ipv4.tcp_syncookies = 1
net.ipv4.conf.all.rp_filter = 1
net.ipv4.conf.all.accept_redirects = 0
net.ipv4.conf.all.send_redirects = 0
net.ipv4.icmp_echo_ignore_broadcasts = 1
net.ipv4.icmp_ignore_bogus_error_responses = 1
net.ipv4.conf.all.log_martians = 1
EOF
sysctl -p /etc/sysctl.d/99-security.conf"#.to_string()),
        });
        
        // Userspace remediations
        self.add_remediation("USERSPACE-PIE", Remediation {
            summary: "Compile binaries as Position Independent Executables (PIE)".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Add -fPIE -pie to compiler flags".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "CFLAGS/CXXFLAGS".to_string(),
                        key: "CFLAGS".to_string(),
                        value: "-fPIE".to_string(),
                        action: ConfigAction::Append,
                    }),
                    verification: Some("readelf -h binary | grep Type".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "For Rust, PIE is enabled by default".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "Cargo.toml".to_string(),
                        key: "profile.release".to_string(),
                        value: "pie = true".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("cargo build --release && readelf -h target/release/binary | grep Type".to_string()),
                },
            ],
            references: vec!["https://wiki.gentoo.org/wiki/Hardened/PIE".to_string()],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::None,
            automatable: true,
            script: Some("export CFLAGS=\"$CFLAGS -fPIE\" CXXFLAGS=\"$CXXFLAGS -fPIE\" LDFLAGS=\"$LDFLAGS -pie\"".to_string()),
        });
        
        self.add_remediation("USERSPACE-RELRO", Remediation {
            summary: "Enable RELRO (Read-Only Relocations) for GOT protection".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Add -Wl,-z,relro,-z,now to linker flags".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "LDFLAGS".to_string(),
                        key: "LDFLAGS".to_string(),
                        value: "-Wl,-z,relro,-z,now".to_string(),
                        action: ConfigAction::Append,
                    }),
                    verification: Some("readelf -l binary | grep GNU_RELRO".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::None,
            automatable: true,
            script: Some("export LDFLAGS=\"$LDFLAGS -Wl,-z,relro,-z,now\"".to_string()),
        });
        
        self.add_remediation("USERSPACE-FORTIFY-SOURCE", Remediation {
            summary: "Enable FORTIFY_SOURCE for buffer overflow protection".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Add -D_FORTIFY_SOURCE=2 to compiler flags".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "CFLAGS/CXXFLAGS".to_string(),
                        key: "CFLAGS".to_string(),
                        value: "-D_FORTIFY_SOURCE=2".to_string(),
                        action: ConfigAction::Append,
                    }),
                    verification: Some("grep -r __chk_fail binary".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::None,
            automatable: true,
            script: Some("export CFLAGS=\"$CFLAGS -D_FORTIFY_SOURCE=2\" CXXFLAGS=\"$CXXFLAGS -D_FORTIFY_SOURCE=2\"".to_string()),
        });
        
        self.add_remediation("USERSPACE-STACK-PROTECTOR", Remediation {
            summary: "Enable stack protector (stack canaries)".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Add -fstack-protector-strong to compiler flags".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "CFLAGS/CXXFLAGS".to_string(),
                        key: "CFLAGS".to_string(),
                        value: "-fstack-protector-strong".to_string(),
                        action: ConfigAction::Append,
                    }),
                    verification: Some("readelf -s binary | grep __stack_chk_fail".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::None,
            automatable: true,
            script: Some("export CFLAGS=\"$CFLAGS -fstack-protector-strong\" CXXFLAGS=\"$CXXFLAGS -fstack-protector-strong\"".to_string()),
        });
        
        self.add_remediation("USERSPACE-CET", Remediation {
            summary: "Enable Control-flow Enforcement Technology (CET)".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Add -fcf-protection=full to compiler flags".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "CFLAGS/CXXFLAGS".to_string(),
                        key: "CFLAGS".to_string(),
                        value: "-fcf-protection=full".to_string(),
                        action: ConfigAction::Append,
                    }),
                    verification: Some("readelf -n binary | grep -i cet".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::Low,
            automatable: true,
            script: Some("export CFLAGS=\"$CFLAGS -fcf-protection=full\" CXXFLAGS=\"$CXXFLAGS -fcf-protection=full\"".to_string()),
        });
        
        // Memory remediations
        self.add_remediation("MEMORY-ASLR", Remediation {
            summary: "Enable full ASLR (Address Space Layout Randomization)".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Set kernel.randomize_va_space = 2".to_string(),
                    command: Some("sysctl -w kernel.randomize_va_space=2".to_string()),
                    config_change: Some(ConfigChange {
                        file: "/etc/sysctl.d/99-security.conf".to_string(),
                        key: "kernel.randomize_va_space".to_string(),
                        value: "2".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("sysctl kernel.randomize_va_space".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Trivial,
            risk: RemediationRisk::None,
            automatable: true,
            script: Some("echo 'kernel.randomize_va_space = 2' >> /etc/sysctl.d/99-security.conf".to_string()),
        });
        
        self.add_remediation("MEMORY-MMAP-MIN-ADDR", Remediation {
            summary: "Set mmap_min_addr to prevent NULL pointer dereference exploits".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Set vm.mmap_min_addr = 65536".to_string(),
                    command: Some("sysctl -w vm.mmap_min_addr=65536".to_string()),
                    config_change: Some(ConfigChange {
                        file: "/etc/sysctl.d/99-security.conf".to_string(),
                        key: "vm.mmap_min_addr".to_string(),
                        value: "65536".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("sysctl vm.mmap_min_addr".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Trivial,
            risk: RemediationRisk::None,
            automatable: true,
            script: Some("echo 'vm.mmap_min_addr = 65536' >> /etc/sysctl.d/99-security.conf".to_string()),
        });
        
        // Network remediations
        self.add_remediation("NETWORK-NFTABLES", Remediation {
            summary: "Configure nftables firewall rules".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Install nftables".to_string(),
                    command: Some("apt-get install -y nftables".to_string()),
                    config_change: None,
                    verification: Some("nft --version".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "Create basic firewall ruleset".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "/etc/nftables.conf".to_string(),
                        key: "".to_string(),
                        value: r#"#!/usr/sbin/nft -f

flush ruleset

table inet filter {
    chain input {
        type filter hook input priority 0; policy drop;
        iif "lo" accept
        ct state established,related accept
        icmp type echo-request limit rate 5/second accept
        tcp dport { 22, 80, 443 } accept
    }
    chain forward {
        type filter hook forward priority 0; policy drop;
    }
    chain output {
        type filter hook output priority 0; policy accept;
    }
}"#.to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("nft list ruleset".to_string()),
                },
                RemediationStep {
                    order: 3,
                    description: "Enable and start nftables service".to_string(),
                    command: Some("systemctl enable --now nftables".to_string()),
                    config_change: None,
                    verification: Some("systemctl status nftables".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Medium,
            risk: RemediationRisk::Medium,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("NETWORK-SSH-CONFIG", Remediation {
            summary: "Harden SSH server configuration".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Update /etc/ssh/sshd_config with secure settings".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "/etc/ssh/sshd_config".to_string(),
                        key: "PermitRootLogin".to_string(),
                        value: "no".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("sshd -T | grep permitrootlogin".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "Disable password authentication".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "/etc/ssh/sshd_config".to_string(),
                        key: "PasswordAuthentication".to_string(),
                        value: "no".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("sshd -T | grep passwordauthentication".to_string()),
                },
                RemediationStep {
                    order: 3,
                    description: "Restart SSH service".to_string(),
                    command: Some("systemctl restart sshd".to_string()),
                    config_change: None,
                    verification: Some("systemctl status sshd".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::Medium,
            automatable: true,
            script: Some(r#"sed -i 's/^#\?PermitRootLogin.*/PermitRootLogin no/' /etc/ssh/sshd_config
sed -i 's/^#\?PasswordAuthentication.*/PasswordAuthentication no/' /etc/ssh/sshd_config
sed -i 's/^#\?PubkeyAuthentication.*/PubkeyAuthentication yes/' /etc/ssh/sshd_config
sed -i 's/^#\?PermitEmptyPasswords.*/PermitEmptyPasswords no/' /etc/ssh/sshd_config
sed -i 's/^#\?X11Forwarding.*/X11Forwarding no/' /etc/ssh/sshd_config
sed -i 's/^#\?AllowAgentForwarding.*/AllowAgentForwarding no/' /etc/ssh/sshd_config
sed -i 's/^#\?AllowTcpForwarding.*/AllowTcpForwarding no/' /etc/ssh/sshd_config
systemctl restart sshd"#.to_string()),
        });
        
        // Container remediations
        self.add_remediation("CONTAINER-ROOTLESS", Remediation {
            summary: "Run containers in rootless mode".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Install rootless container runtime (Podman)".to_string(),
                    command: Some("apt-get install -y podman".to_string()),
                    config_change: None,
                    verification: Some("podman info --format '{{.Host.Security.Rootless}}'".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "Enable user namespaces".to_string(),
                    command: Some("echo 'user.max_user_namespaces=28633' > /etc/sysctl.d/userns.conf && sysctl -p /etc/sysctl.d/userns.conf".to_string()),
                    config_change: Some(ConfigChange {
                        file: "/etc/sysctl.d/userns.conf".to_string(),
                        key: "user.max_user_namespaces".to_string(),
                        value: "28633".to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("sysctl user.max_user_namespaces".to_string()),
                },
                RemediationStep {
                    order: 3,
                    description: "Configure subuid/subgid for user".to_string(),
                    command: Some("usermod --add-subuids 100000-165535 --add-subgids 100000-165535 $USER".to_string()),
                    config_change: None,
                    verification: Some("cat /etc/subuid /etc/subgid".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Medium,
            risk: RemediationRisk::Low,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("CONTAINER-SECCOMP-PROFILE", Remediation {
            summary: "Apply custom seccomp profiles to containers".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Create custom seccomp profile".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: "/etc/containers/seccomp.json".to_string(),
                        key: "".to_string(),
                        value: r#"{
    "defaultAction": "SCMP_ACT_ERRNO",
    "architectures": ["SCMP_ARCH_X86_64", "SCMP_ARCH_X86", "SCMP_ARCH_X32"],
    "syscalls": [
        {"names": ["read", "write", "open", "close", "stat", "fstat", "lstat", "poll", "lseek", "mmap", "mprotect", "munmap", "brk", "rt_sigaction", "rt_sigprocmask", "rt_sigreturn", "ioctl", "pread64", "pwrite64", "readv", "writev", "access", "pipe", "select", "sched_yield", "mremap", "msync", "mincore", "madvise", "shmget", "shmat", "shmctl", "dup", "dup2", "pause", "nanosleep", "getitimer", "alarm", "setitimer", "getpid", "sendfile", "socket", "connect", "accept", "sendto", "recvfrom", "sendmsg", "recvmsg", "shutdown", "bind", "listen", "getsockname", "getpeername", "socketpair", "setsockopt", "getsockopt", "clone", "fork", "vfork", "exit", "wait4", "kill", "uname", "semget", "semop", "semctl", "shmdt", "msgget", "msgsnd", "msgrcv", "msgctl", "fcntl", "flock", "fsync", "fdatasync", "truncate", "ftruncate", "getdents", "getcwd", "chdir", "fchdir", "rename", "mkdir", "rmdir", "creat", "link", "unlink", "symlink", "readlink", "chmod", "fchmod", "chown", "fchown", "lchown", "umask", "gettimeofday", "getrlimit", "getrusage", "sysinfo", "times", "ptrace", "getuid", "syslog", "getgid", "setuid", "setgid", "geteuid", "getegid", "setpgid", "getppid", "getpgrp", "setsid", "getgroups", "setgroups", "setreuid", "setregid", "setresuid", "setresgid", "getresuid", "getresgid", "getpgid", "setfsuid", "setfsgid", "getsid", "capget", "capset", "rt_sigpending", "rt_sigtimedwait", "rt_sigqueueinfo", "rt_sigsuspend", "sigaltstack", "utime", "mknod", "uselib", "personality", "ustat", "statfs", "fstatfs", "sysfs", "getpriority", "setpriority", "sched_setparam", "sched_getparam", "sched_setscheduler", "sched_getscheduler", "sched_get_priority_max", "sched_get_priority_min", "sched_rr_get_interval", "mlock", "munlock", "mlockall", "munlockall", "vhangup", "modify_ldt", "pivot_root", "_sysctl", "prctl", "arch_prctl", "adjtimex", "setrlimit", "chroot", "sync", "acct", "settimeofday", "mount", "umount2", "swapon", "swapoff", "reboot", "sethostname", "setdomainname", "iopl", "ioperm", "create_module", "init_module", "delete_module", "get_kernel_syms", "query_module", "quotactl", "nfsservctl", "getpmsg", "putpmsg", "afs_syscall", "tuxcall", "security", "gettid", "readahead", "setxattr", "lsetxattr", "fsetxattr", "getxattr", "lgetxattr", "fgetxattr", "listxattr", "llistxattr", "flistxattr", "removexattr", "lremovexattr", "fremovexattr", "tkill", "time", "futex", "sched_setaffinity", "sched_getaffinity", "set_thread_area", "io_setup", "io_destroy", "io_getevents", "io_submit", "io_cancel", "get_thread_area", "lookup_dcookie", "epoll_create", "epoll_ctl_old", "epoll_wait_old", "remap_file_pages", "getdents64", "set_tid_address", "restart_syscall", "semtimedop", "fadvise64", "timer_create", "timer_settime", "timer_gettime", "timer_getoverrun", "timer_delete", "clock_settime", "clock_gettime", "clock_getres", "clock_nanosleep", "exit_group", "epoll_wait", "epoll_ctl", "tgkill", "utimes", "vserver", "mbind", "set_mempolicy", "get_mempolicy", "mq_open", "mq_unlink", "mq_timedsend", "mq_timedreceive", "mq_notify", "mq_getattr", "kexec_load", "waitid", "add_key", "request_key", "keyctl", "ioprio_set", "ioprio_get", "inotify_init", "inotify_add_watch", "inotify_rm_watch", "migrate_pages", "openat", "mkdirat", "mknodat", "fchownat", "futimesat", "newfstatat", "unlinkat", "renameat", "linkat", "symlinkat", "readlinkat", "fchmodat", "fchownat", "pselect6", "ppoll", "unshare", "set_robust_list", "get_robust_list", "splice", "tee", "sync_file_range", "vmsplice", "move_pages", "utimensat", "epoll_pwait", "signalfd", "timerfd_create", "eventfd", "fallocate", "timerfd_settime", "timerfd_gettime", "accept4", "signalfd4", "eventfd2", "epoll_create1", "dup3", "pipe2", "inotify_init1", "preadv", "pwritev", "rt_tgsigqueueinfo", "perf_event_open", "recvmmsg", "fanotify_init", "fanotify_mark", "prlimit64", "name_to_handle_at", "open_by_handle_at", "clock_adjtime", "syncfs", "sendmmsg", "setns", "getcpu", "process_vm_readv", "process_vm_writev", "kcmp", "finit_module", "sched_setattr", "sched_getattr", "renameat2", "seccomp", "getrandom", "memfd_create", "kexec_file_load", "bpf", "execveat", "userfaultfd", "membarrier", "mlock2", "copy_file_range", "preadv2", "pwritev2", "pkey_mprotect", "pkey_alloc", "pkey_free", "statx", "io_pgetevents", "rseq", "pidfd_send_signal", "io_uring_setup", "io_uring_enter", "io_uring_register", "open_tree", "move_mount", "fsopen", "fsconfig", "fsmount", "fspick", "pidfd_open", "clone3", "close_range", "openat2", "pidfd_getfd", "faccessat2", "process_madvise", "epoll_pwait2", "mount_setattr", "quotactl_fd", "landlock_create_ruleset", "landlock_add_rule", "landlock_restrict_self", "memfd_secret", "process_mrelease", "futex_waitv", "set_mempolicy_home_node", "cachestat", "fchmodat2", "map_shadow_stack", "futex_wake", "futex_wait", "futex_requeue", "membarrier"]}
    ]
}"#.to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: Some("cat /etc/containers/seccomp.json | jq .".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "Run container with custom seccomp profile".to_string(),
                    command: Some("podman run --security-opt seccomp=/etc/containers/seccomp.json myimage".to_string()),
                    config_change: None,
                    verification: None,
                },
            ],
            references: vec![],
            effort: RemediationEffort::Medium,
            risk: RemediationRisk::Low,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("CONTAINER-READONLY-ROOTFS", Remediation {
            summary: "Run containers with read-only root filesystem".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Add --read-only flag to container run command".to_string(),
                    command: Some("podman run --read-only myimage".to_string()),
                    config_change: None,
                    verification: Some("podman inspect container | grep ReadonlyRootfs".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "Mount tmpfs for writable directories".to_string(),
                    command: Some("podman run --read-only --tmpfs /run --tmpfs /tmp myimage".to_string()),
                    config_change: None,
                    verification: None,
                },
            ],
            references: vec![],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::Low,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("CONTAINER-PRIVILEGED", Remediation {
            summary: "Remove privileged mode from containers".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Remove --privileged flag and use specific capabilities".to_string(),
                    command: Some("podman run --cap-add=CAP_NET_ADMIN --cap-add=CAP_SYS_ADMIN myimage".to_string()),
                    config_change: None,
                    verification: Some("podman inspect container | grep Privileged".to_string()),
                },
            ],
            references: vec![],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::High,
            automatable: true,
            script: None,
        });
        
        // Supply chain remediations
        self.add_remediation("SUPPLY-CHAIN-SBOM", Remediation {
            summary: "Generate and maintain Software Bill of Materials (SBOM)".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Install syft for SBOM generation".to_string(),
                    command: Some("curl -sSfL https://raw.githubusercontent.com/anchore/syft/main/install.sh | sh -s -- -b /usr/local/bin".to_string()),
                    config_change: None,
                    verification: Some("syft --version".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "Generate SBOM for project".to_string(),
                    command: Some("syft packages dir:. -o spdx-json=sbom.spdx.json".to_string()),
                    config_change: None,
                    verification: Some("cat sbom.spdx.json | jq .".to_string()),
                },
                RemediationStep {
                    order: 3,
                    description: "Add SBOM generation to CI/CD pipeline".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: ".github/workflows/sbom.yml".to_string(),
                        key: "".to_string(),
                        value: r#"name: Generate SBOM
on: [push, release]
jobs:
  sbom:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Generate SBOM
        uses: anchore/sbom-action@v0
        with:
          path: .
          format: spdx-json
          output-file: sbom.spdx.json
      - name: Upload SBOM
        uses: actions/upload-artifact@v4
        with:
          name: sbom
          path: sbom.spdx.json"#.to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: None,
                },
            ],
            references: vec!["https://ntia.gov/SBOM".to_string()],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::None,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("SUPPLY-CHAIN-PACKAGE-SIGNING", Remediation {
            summary: "Sign packages and verify signatures".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Install cosign for keyless signing".to_string(),
                    command: Some("curl -sSfL https://github.com/sigstore/cosign/releases/latest/download/cosign-linux-amd64 -o /usr/local/bin/cosign && chmod +x /usr/local/bin/cosign".to_string()),
                    config_change: None,
                    verification: Some("cosign version".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "Sign container image".to_string(),
                    command: Some("cosign sign --yes myregistry.com/myimage:latest".to_string()),
                    config_change: None,
                    verification: Some("cosign verify myregistry.com/myimage:latest".to_string()),
                },
                RemediationStep {
                    order: 3,
                    description: "Verify signatures in CI/CD".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: ".github/workflows/verify.yml".to_string(),
                        key: "".to_string(),
                        value: r#"name: Verify Signatures
on: [pull_request]
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - uses: sigstore/cosign-installer@v3
      - name: Verify image
        run: cosign verify myregistry.com/myimage:${{ github.sha }}"#.to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: None,
                },
            ],
            references: vec!["https://sigstore.dev/".to_string()],
            effort: RemediationEffort::Medium,
            risk: RemediationRisk::Low,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("SUPPLY-CHAIN-DEPENDENCY", Remediation {
            summary: "Update vulnerable dependencies".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Run dependency audit".to_string(),
                    command: Some("cargo audit".to_string()),
                    config_change: None,
                    verification: None,
                },
                RemediationStep {
                    order: 2,
                    description: "Update dependencies to patched versions".to_string(),
                    command: Some("cargo update".to_string()),
                    config_change: None,
                    verification: Some("cargo audit".to_string()),
                },
                RemediationStep {
                    order: 3,
                    description: "Enable Dependabot for automated updates".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: ".github/dependabot.yml".to_string(),
                        key: "".to_string(),
                        value: r#"version: 2
updates:
  - package-ecosystem: "cargo"
    directory: "/"
    schedule:
      interval: "weekly"
    open-pull-requests-limit: 10"#.to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: None,
                },
            ],
            references: vec![],
            effort: RemediationEffort::Low,
            risk: RemediationRisk::Low,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("SUPPLY-CHAIN-LOCKFILE", Remediation {
            summary: "Ensure lockfiles are present and committed".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Generate lockfile for package manager".to_string(),
                    command: Some("cargo generate-lockfile".to_string()),
                    config_change: None,
                    verification: Some("git status Cargo.lock".to_string()),
                },
                RemediationStep {
                    order: 2,
                    description: "Commit lockfile to version control".to_string(),
                    command: Some("git add Cargo.lock && git commit -m 'Add lockfile'".to_string()),
                    config_change: None,
                    verification: None,
                },
            ],
            references: vec![],
            effort: RemediationEffort::Trivial,
            risk: RemediationRisk::None,
            automatable: true,
            script: None,
        });
        
        self.add_remediation("SUPPLY-CHAIN-PROVENANCE", Remediation {
            summary: "Generate build provenance (SLSA)".to_string(),
            steps: vec![
                RemediationStep {
                    order: 1,
                    description: "Add SLSA GitHub Actions workflow".to_string(),
                    command: None,
                    config_change: Some(ConfigChange {
                        file: ".github/workflows/slsa.yml".to_string(),
                        key: "".to_string(),
                        value: r#"name: SLSA Provenance
on:
  release:
    types: [published]
permissions:
  contents: read
  id-token: write
  attestations: write
jobs:
  provenance:
    uses: slsa-framework/slsa-github-generator/.github/workflows/generator_generic_slsa3.yml@v1.9.0
    with:
      base64-subjects: "${{ hashFiles('artifacts/*') }}"
      upload-assets: true"#.to_string(),
                        action: ConfigAction::Set,
                    }),
                    verification: None,
                },
            ],
            references: vec!["https://slsa.dev/".to_string()],
            effort: RemediationEffort::Medium,
            risk: RemediationRisk::None,
            automatable: true,
            script: None,
        });
    }
    
    fn add_remediation(&mut self, check_id: &str, remediation: Remediation) {
        self.remediations.insert(check_id.to_string(), remediation);
    }
    
    pub fn get_remediation(&self, check_id: &str) -> Option<Remediation> {
        self.remediations.get(check_id).cloned()
    }
    
    pub fn get_all(&self) -> &HashMap<String, Remediation> {
        &self.remediations
    }
}

impl Default for RemediationDatabase {
    fn default() -> Self {
        Self::new()
    }
}