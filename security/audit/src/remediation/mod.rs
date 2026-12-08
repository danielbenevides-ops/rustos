use crate::common::types::*;
use std::collections::HashMap;

pub struct RemediationEngine {
    remediations: HashMap<String, Remediation>,
}

impl RemediationEngine {
    pub fn new() -> Self {
        let mut engine = Self {
            remediations: HashMap::new(),
        };
        engine.load_default_remediations();
        engine
    }
    
    fn load_default_remediations(&mut self) {
        // Kernel hardening remediations
        self.add_remediation("KH-001", Remediation {
            summary: "Enable CONFIG_HARDENED_USERCOPY in kernel configuration".to_string(),
            steps: vec![
                "Edit kernel configuration (.config or use make menuconfig)".to_string(),
                "Set CONFIG_HARDENED_USERCOPY=y".to_string(),
                "Rebuild and install kernel".to_string(),
                "Reboot into new kernel".to_string(),
            ],
            commands: vec![
                "make menuconfig # Enable Security options -> Hardened usercopy".to_string(),
                "make -j$(nproc) && make modules_install install".to_string(),
                "update-grub && reboot".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: ".config".to_string(),
                    setting: "CONFIG_HARDENED_USERCOPY".to_string(),
                    current_value: Some("not set".to_string()),
                    recommended_value: "y".to_string(),
                    description: "Enable hardened usercopy to validate memory copies between kernel and userspace".to_string(),
                },
            ],
            reboot_required: true,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::Medium,
        });
        
        self.add_remediation("KH-002", Remediation {
            summary: "Enable Kernel Page Table Isolation (KPTI)".to_string(),
            steps: vec![
                "Verify kernel config has CONFIG_PAGE_TABLE_ISOLATION=y".to_string(),
                "Ensure kernel command line doesn't contain 'nopti' or 'pti=off'".to_string(),
                "Reboot if changes made".to_string(),
            ],
            commands: vec![
                "grep CONFIG_PAGE_TABLE_ISOLATION /boot/config-$(uname -r)".to_string(),
                "grep -v nopti /etc/default/grub > /tmp/grub && mv /tmp/grub /etc/default/grub".to_string(),
                "update-grub && reboot".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/default/grub".to_string(),
                    setting: "GRUB_CMDLINE_LINUX_DEFAULT".to_string(),
                    current_value: None,
                    recommended_value: "remove nopti if present".to_string(),
                    description: "Ensure KPTI is not disabled via kernel command line".to_string(),
                },
            ],
            reboot_required: true,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::Low,
        });
        
        self.add_remediation("KH-003", Remediation {
            summary: "Enable kernel lockdown mode".to_string(),
            steps: vec![
                "Enable kernel lockdown via kernel command line or EFI variables".to_string(),
                "Add 'lockdown=confidentiality' or 'lockdown=integrity' to GRUB_CMDLINE_LINUX_DEFAULT".to_string(),
                "Update grub and reboot".to_string(),
            ],
            commands: vec![
                "sed -i 's/GRUB_CMDLINE_LINUX_DEFAULT=\"/&lockdown=confidentiality /' /etc/default/grub".to_string(),
                "update-grub && reboot".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/default/grub".to_string(),
                    setting: "GRUB_CMDLINE_LINUX_DEFAULT".to_string(),
                    current_value: None,
                    recommended_value: "add lockdown=confidentiality".to_string(),
                    description: "Enable kernel lockdown in confidentiality mode".to_string(),
                },
            ],
            reboot_required: true,
            risk_level: RiskLevel::Medium,
            effort: EffortLevel::Low,
        });
        
        // Userspace hardening remediations
        self.add_remediation("UH-001", Remediation {
            summary: "Rebuild packages with PIE enabled".to_string(),
            steps: vec![
                "Ensure compiler flags include -fPIE -pie".to_string(),
                "For GCC: Add to CFLAGS/CXXFLAGS: -fPIE -pie".to_string(),
                "For Clang: Add -fPIE -pie".to_string(),
                "Rebuild affected packages".to_string(),
            ],
            commands: vec![
                "echo 'CFLAGS=\"-fPIE -pie\"' >> /etc/portage/make.conf".to_string(),
                "echo 'CXXFLAGS=\"-fPIE -pie\"' >> /etc/portage/make.conf".to_string(),
                "emerge -e @world".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/portage/make.conf".to_string(),
                    setting: "CFLAGS".to_string(),
                    current_value: None,
                    recommended_value: "-fPIE -pie -O2 -pipe".to_string(),
                    description: "Enable PIE by default for all packages".to_string(),
                },
            ],
            reboot_required: false,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::High,
        });
        
        self.add_remediation("UH-002", Remediation {
            summary: "Enable Full RELRO for binaries".to_string(),
            steps: vec![
                "Add -Wl,-z,relro,-z,now to LDFLAGS".to_string(),
                "Rebuild packages with new linker flags".to_string(),
            ],
            commands: vec![
                "echo 'LDFLAGS=\"-Wl,-z,relro,-z,now\"' >> /etc/portage/make.conf".to_string(),
                "emerge -e @world".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/portage/make.conf".to_string(),
                    setting: "LDFLAGS".to_string(),
                    current_value: None,
                    recommended_value: "-Wl,-z,relro,-z,now".to_string(),
                    description: "Enable full RELRO and BIND_NOW".to_string(),
                },
            ],
            reboot_required: false,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::High,
        });
        
        self.add_remediation("UH-003", Remediation {
            summary: "Enable FORTIFY_SOURCE for userspace".to_string(),
            steps: vec![
                "Add -D_FORTIFY_SOURCE=2 to CFLAGS/CXXFLAGS".to_string(),
                "Ensure optimization level is -O2 or higher".to_string(),
                "Rebuild packages".to_string(),
            ],
            commands: vec![
                "sed -i 's/CFLAGS=\"/& -D_FORTIFY_SOURCE=2/' /etc/portage/make.conf".to_string(),
                "emerge -e @world".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/portage/make.conf".to_string(),
                    setting: "CFLAGS".to_string(),
                    current_value: None,
                    recommended_value: "-D_FORTIFY_SOURCE=2".to_string(),
                    description: "Enable FORTIFY_SOURCE level 2".to_string(),
                },
            ],
            reboot_required: false,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::High,
        });
        
        // Memory protection remediations
        self.add_remediation("MP-003", Remediation {
            summary: "Enable SELinux in enforcing mode".to_string(),
            steps: vec![
                "Install SELinux policy packages".to_string(),
                "Set SELinux to permissive mode first: setenforce 0".to_string(),
                "Relabel filesystem: autorelabel".to_string(),
                "Set SELinux to enforcing: setenforce 1".to_string(),
                "Update /etc/selinux/config to set SELINUX=enforcing".to_string(),
            ],
            commands: vec![
                "dnf install -y selinux-policy-targeted".to_string(),
                "setenforce 0".to_string(),
                "touch /.autorelabel".to_string(),
                "reboot".to_string(),
                "setenforce 1".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/selinux/config".to_string(),
                    setting: "SELINUX".to_string(),
                    current_value: Some("permissive".to_string()),
                    recommended_value: "enforcing".to_string(),
                    description: "Set SELinux to enforcing mode".to_string(),
                },
            ],
            reboot_required: true,
            risk_level: RiskLevel::Medium,
            effort: EffortLevel::Medium,
        });
        
        self.add_remediation("MP-004", Remediation {
            summary: "Enable and configure AppArmor".to_string(),
            steps: vec![
                "Install AppArmor utilities: apt install apparmor apparmor-utils".to_string(),
                "Enable AppArmor service: systemctl enable --now apparmor".to_string(),
                "Put profiles in enforce mode: aa-enforce /etc/apparmor.d/*".to_string(),
            ],
            commands: vec![
                "apt install -y apparmor apparmor-utils".to_string(),
                "systemctl enable --now apparmor".to_string(),
                "aa-enforce /etc/apparmor.d/*".to_string(),
            ],
            config_changes: vec![],
            reboot_required: false,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::Low,
        });
        
        // Network security remediations
        self.add_remediation("NS-005", Remediation {
            summary: "Harden SSH daemon configuration".to_string(),
            steps: vec![
                "Edit /etc/ssh/sshd_config with secure settings".to_string(),
                "Disable root login, password auth, enable key auth only".to_string(),
                "Configure strong ciphers, MACs, and key exchange algorithms".to_string(),
                "Restart sshd service".to_string(),
            ],
            commands: vec![
                "cp /etc/ssh/sshd_config /etc/ssh/sshd_config.backup".to_string(),
                "cat > /etc/ssh/sshd_config << 'EOF'\n# Hardened SSH Config\nPermitRootLogin no\nPasswordAuthentication no\nPubkeyAuthentication yes\nPermitEmptyPasswords no\nChallengeResponseAuthentication no\nUsePAM yes\nX11Forwarding no\nPrintMotd no\nClientAliveInterval 300\nClientAliveCountMax 2\nLoginGraceTime 60\nMaxAuthTries 3\nMaxSessions 2\nProtocol 2\nCiphers chacha20-poly1305@openssh.com,aes256-gcm@openssh.com,aes128-gcm@openssh.com\nMACs hmac-sha2-512-etm@openssh.com,hmac-sha2-256-etm@openssh.com,umac-128-etm@openssh.com\nKexAlgorithms curve25519-sha256,curve25519-sha256@libssh.org,diffie-hellman-group16-sha512\nHostKeyAlgorithms ssh-ed25519,ssh-rsa,rsa-sha2-512,rsa-sha2-256\nPermitUserEnvironment no\nAllowAgentForwarding no\nAllowTcpForwarding no\nPermitTunnel no\nDebianBanner no\nBanner /etc/ssh/banner\nEOF".to_string(),
                "systemctl restart sshd".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/ssh/sshd_config".to_string(),
                    setting: "PermitRootLogin".to_string(),
                    current_value: Some("yes".to_string()),
                    recommended_value: "no".to_string(),
                    description: "Disable root login".to_string(),
                },
                ConfigChange {
                    file: "/etc/ssh/sshd_config".to_string(),
                    setting: "PasswordAuthentication".to_string(),
                    current_value: Some("yes".to_string()),
                    recommended_value: "no".to_string(),
                    description: "Disable password authentication".to_string(),
                },
            ],
            reboot_required: false,
            risk_level: RiskLevel::Medium,
            effort: EffortLevel::Low,
        });
        
        self.add_remediation("NS-011", Remediation {
            summary: "Harden TCP/IP stack sysctl parameters".to_string(),
            steps: vec![
                "Create /etc/sysctl.d/99-hardening.conf with secure defaults".to_string(),
                "Apply sysctl settings".to_string(),
            ],
            commands: vec![
                "cat > /etc/sysctl.d/99-hardening.conf << 'EOF'\n# TCP/IP Hardening\nnet.ipv4.tcp_syncookies = 1\nnet.ipv4.tcp_synack_retries = 2\nnet.ipv4.tcp_syn_retries = 3\nnet.ipv4.tcp_max_syn_backlog = 4096\nnet.ipv4.tcp_rfc1337 = 1\nnet.ipv4.conf.all.rp_filter = 1\nnet.ipv4.conf.default.rp_filter = 1\nnet.ipv4.conf.all.accept_source_route = 0\nnet.ipv4.conf.default.accept_source_route = 0\nnet.ipv4.conf.all.accept_redirects = 0\nnet.ipv4.conf.default.accept_redirects = 0\nnet.ipv4.conf.all.secure_redirects = 0\nnet.ipv4.conf.default.secure_redirects = 0\nnet.ipv4.conf.all.send_redirects = 0\nnet.ipv4.conf.default.send_redirects = 0\nnet.ipv4.conf.all.log_martians = 1\nnet.ipv4.conf.default.log_martians = 1\nnet.ipv4.icmp_echo_ignore_broadcasts = 1\nnet.ipv4.icmp_ignore_bogus_error_responses = 1\nnet.ipv4.tcp_timestamps = 0\nEOF".to_string(),
                "sysctl --system".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/sysctl.d/99-hardening.conf".to_string(),
                    setting: "net.ipv4.tcp_syncookies".to_string(),
                    current_value: Some("0".to_string()),
                    recommended_value: "1".to_string(),
                    description: "Enable TCP SYN cookies".to_string(),
                },
            ],
            reboot_required: false,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::Low,
        });
        
        self.add_remediation("NS-012", Remediation {
            summary: "Configure firewall with default deny policy".to_string(),
            steps: vec![
                "Install and enable nftables or firewalld".to_string(),
                "Create default deny rules for INPUT chain".to_string(),
                "Allow only necessary services".to_string(),
                "Enable and start firewall service".to_string(),
            ],
            commands: vec![
                "apt install -y nftables".to_string(),
                "cat > /etc/nftables.conf << 'EOF'\n#!/usr/sbin/nft -f\nflush ruleset\n\ntable inet filter {\n    chain input {\n        type filter hook input priority 0; policy drop;\n        iif lo accept\n        ct state established,related accept\n        ct state invalid drop\n        tcp dport 22 accept\n        # Add other allowed ports here\n    }\n    chain forward {\n        type filter hook forward priority 0; policy drop;\n    }\n    chain output {\n        type filter hook output priority 0; policy accept;\n    }\n}\nEOF".to_string(),
                "systemctl enable --now nftables".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/nftables.conf".to_string(),
                    setting: "policy".to_string(),
                    current_value: Some("accept".to_string()),
                    recommended_value: "drop".to_string(),
                    description: "Set default policy to drop for INPUT chain".to_string(),
                },
            ],
            reboot_required: false,
            risk_level: RiskLevel::Medium,
            effort: EffortLevel::Low,
        });
        
        // Container security remediations
        self.add_remediation("CS-001", Remediation {
            summary: "Configure rootless container runtime".to_string(),
            steps: vec![
                "Install podman for rootless containers".to_string(),
                "Configure /etc/subuid and /etc/subgid for user namespace mapping".to_string(),
                "Install slirp4netns and fuse-overlayfs for rootless networking/storage".to_string(),
            ],
            commands: vec![
                "apt install -y podman slirp4netns fuse-overlayfs".to_string(),
                "echo '$(whoami):100000:65536' | sudo tee -a /etc/subuid".to_string(),
                "echo '$(whoami):100000:65536' | sudo tee -a /etc/subgid".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/subuid".to_string(),
                    setting: "subuid range".to_string(),
                    current_value: None,
                    recommended_value: "user:100000:65536".to_string(),
                    description: "Allocate subordinate UIDs for rootless containers".to_string(),
                },
            ],
            reboot_required: false,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::Low,
        });
        
        self.add_remediation("CS-004", Remediation {
            summary: "Enable cgroups v2 unified hierarchy".to_string(),
            steps: vec![
                "Add systemd.unified_cgroup_hierarchy=1 to kernel command line".to_string(),
                "Update GRUB and reboot".to_string(),
            ],
            commands: vec![
                "sed -i 's/GRUB_CMDLINE_LINUX_DEFAULT=\"/& systemd.unified_cgroup_hierarchy=1/' /etc/default/grub".to_string(),
                "update-grub && reboot".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/default/grub".to_string(),
                    setting: "GRUB_CMDLINE_LINUX_DEFAULT".to_string(),
                    current_value: None,
                    recommended_value: "add systemd.unified_cgroup_hierarchy=1".to_string(),
                    description: "Enable cgroups v2 unified hierarchy".to_string(),
                },
            ],
            reboot_required: true,
            risk_level: RiskLevel::Medium,
            effort: EffortLevel::Low,
        });
        
        // Supply chain remediations
        self.add_remediation("SC-001", Remediation {
            summary: "Configure reproducible builds".to_string(),
            steps: vec![
                "Set SOURCE_DATE_EPOCH in build environment".to_string(),
                "Use deterministic build tools (bazel, nix, or configure compiler flags)".to_string(),
                "Strip non-deterministic information from binaries".to_string(),
            ],
            commands: vec![
                "export SOURCE_DATE_EPOCH=$(date +%s)".to_string(),
                "apt install -y diffoscope disorderfs strip-nondeterminism".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "build environment".to_string(),
                    setting: "SOURCE_DATE_EPOCH".to_string(),
                    current_value: None,
                    recommended_value: "fixed timestamp".to_string(),
                    description: "Set fixed timestamp for reproducible builds".to_string(),
                },
            ],
            reboot_required: false,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::Medium,
        });
        
        self.add_remediation("SC-002", Remediation {
            summary: "Generate SBOM for all artifacts".to_string(),
            steps: vec![
                "Install syft or cyclonedx-cli".to_string(),
                "Integrate SBOM generation into CI/CD pipeline".to_string(),
                "Store SBOMs alongside artifacts".to_string(),
            ],
            commands: vec![
                "curl -sSfL https://raw.githubusercontent.com/anchore/syft/main/install.sh | sh -s -- -b /usr/local/bin".to_string(),
                "syft packages dir:. -o spdx-json=sbom.spdx.json".to_string(),
            ],
            config_changes: vec![],
            reboot_required: false,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::Low,
        });
        
        self.add_remediation("SC-003", Remediation {
            summary: "Enable package signature verification".to_string(),
            steps: vec![
                "Configure package manager to require signatures".to_string(),
                "Import distribution signing keys".to_string(),
                "Disable unsigned repositories".to_string(),
            ],
            commands: vec![
                "echo 'gpgcheck=1' >> /etc/dnf/dnf.conf".to_string(),
                "echo 'repo_gpgcheck=1' >> /etc/dnf/dnf.conf".to_string(),
                "rpm --import /etc/pki/rpm-gpg/RPM-GPG-KEY-*".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: "/etc/dnf/dnf.conf".to_string(),
                    setting: "gpgcheck".to_string(),
                    current_value: Some("0".to_string()),
                    recommended_value: "1".to_string(),
                    description: "Enable GPG signature verification for packages".to_string(),
                },
            ],
            reboot_required: false,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::Low,
        });
        
        self.add_remediation("SC-008", Remediation {
            summary: "Secure CI/CD pipeline".to_string(),
            steps: vec![
                "Use pinned action versions (commit SHA)".to_string(),
                "Restrict permissions for GitHub Actions workflows".to_string(),
                "Enable secret scanning".to_string(),
                "Require approvals for production deployments".to_string(),
            ],
            commands: vec![
                "gitleaks install".to_string(),
            ],
            config_changes: vec![
                ConfigChange {
                    file: ".github/workflows/*.yml".to_string(),
                    setting: "permissions".to_string(),
                    current_value: None,
                    recommended_value: "read-only by default".to_string(),
                    description: "Set minimal permissions for workflows".to_string(),
                },
            ],
            reboot_required: false,
            risk_level: RiskLevel::Low,
            effort: EffortLevel::Medium,
        });
    }
    
    fn add_remediation(&mut self, check_id: &str, remediation: Remediation) {
        self.remediations.insert(check_id.to_string(), remediation);
    }
    
    pub fn get_remediation(&self, check_id: &str) -> Option<&Remediation> {
        self.remediations.get(check_id)
    }
    
    pub fn apply_remediation(&self, finding: &mut Finding) {
        if let Some(remediation) = self.get_remediation(&finding.check_id) {
            finding.remediation = Some(remediation.clone());
        }
    }
}