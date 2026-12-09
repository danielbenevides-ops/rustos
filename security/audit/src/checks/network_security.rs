use crate::common::types::*;
use crate::common::utils::*;
use crate::common::error::*;
use anyhow::Result;
use std::path::Path;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

/// Register all network security checks
pub fn register_checks(checks: &mut Vec<Check>) {
    // Register common checks
    checks.extend(vec![
        Check {
            id: "NS-001".to_string(),
            name: "nftables Firewall Configuration".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::High,
            description: "Verifies nftables is installed, enabled, and has a default deny policy".to_string(),
            references: vec![
                Reference {
                    title: "nftables Documentation".to_string(),
                    url: "https://wiki.nftables.org/wiki-nftables/index.php/Main_Page".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.4.1".to_string(),
                    title: "Ensure nftables is configured".to_string(),
                },
            ],
            run: check_nftables,
        },
        Check {
            id: "NS-002".to_string(),
            name: "WireGuard VPN Configuration".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::Medium,
            description: "Checks for WireGuard installation, configuration, and active tunnels".to_string(),
            references: vec![
                Reference {
                    title: "WireGuard Documentation".to_string(),
                    url: "https://www.wireguard.com/quickstart/".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_wireguard,
        },
        Check {
            id: "NS-003".to_string(),
            name: "DNS over HTTPS/TLS (DoH/DoT)".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::Medium,
            description: "Verifies encrypted DNS is configured (systemd-resolved, unbound, or dnsmasq)".to_string(),
            references: vec![
                Reference {
                    title: "DoH/DoT Documentation".to_string(),
                    url: "https://www.rfc-editor.org/rfc/rfc8484.html".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_doh_dot,
        },
        Check {
            id: "NS-004".to_string(),
            name: "Certificate Pinning and Validation".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::High,
            description: "Checks for certificate pinning in applications and proper TLS validation".to_string(),
            references: vec![
                Reference {
                    title: "Certificate Pinning Documentation".to_string(),
                    url: "https://owasp.org/www-project-mobile-security-testing-guide/v1.3.1/MSTG-Network/".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_cert_pinning,
        },
        Check {
            id: "NS-005".to_string(),
            name: "SSH Hardening".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::Critical,
            description: "Comprehensive SSH daemon configuration audit".to_string(),
            references: vec![
                Reference {
                    title: "SSH Hardening Guide".to_string(),
                    url: "https://infosec.mozilla.org/guidelines/openssh.html".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.4.2".to_string(),
                    title: "Ensure SSH is hardened".to_string(),
                },
            ],
            run: check_ssh_hardening,
        },
        Check {
            id: "NS-006".to_string(),
            name: "TLS Configuration".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::High,
            description: "Checks system-wide TLS configuration and cipher suites".to_string(),
            references: vec![
                Reference {
                    title: "Mozilla TLS Guidelines".to_string(),
                    url: "https://wiki.mozilla.org/Security/Server_Side_TLS".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.4.3".to_string(),
                    title: "Ensure TLS is properly configured".to_string(),
                },
            ],
            run: check_tls_config,
        },
        Check {
            id: "NS-007".to_string(),
            name: "Open Ports and Services".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::High,
            description: "Scans for open ports and identifies unnecessary services".to_string(),
            references: vec![
                Reference {
                    title: "Port Scanning Documentation".to_string(),
                    url: "https://nmap.org/book/man-port-scanning.html".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.4.4".to_string(),
                    title: "Ensure only required ports are open".to_string(),
                },
            ],
            run: check_open_ports,
        },
        Check {
            id: "NS-008".to_string(),
            name: "Network Namespace Isolation".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::Medium,
            description: "Checks for network namespace usage and isolation".to_string(),
            references: vec![
                Reference {
                    title: "Network Namespaces Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/networking/netns.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_network_namespaces,
        },
        Check {
            id: "NS-009".to_string(),
            name: "IPv6 Security".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::Medium,
            description: "Verifies IPv6 security settings (router advertisements, privacy extensions, etc.)".to_string(),
            references: vec![
                Reference {
                    title: "IPv6 Security Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/networking/ipv6.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_ipv6_security,
        },
        Check {
            id: "NS-010".to_string(),
            name: "Network Time Security (NTS)".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::Medium,
            description: "Checks for NTS (Network Time Security) or authenticated NTP".to_string(),
            references: vec![
                Reference {
                    title: "NTS Documentation".to_string(),
                    url: "https://www.rfc-editor.org/rfc/rfc8915.html".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_nts,
        },
        Check {
            id: "NS-011".to_string(),
            name: "TCP/IP Stack Hardening".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::High,
            description: "Verifies TCP/IP stack hardening parameters (syncookies, rp_filter, etc.)".to_string(),
            references: vec![
                Reference {
                    title: "TCP/IP Hardening Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/networking/ip-sysctl.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.4.5".to_string(),
                    title: "Ensure TCP/IP stack is hardened".to_string(),
                },
            ],
            run: check_tcpip_hardening,
        },
        Check {
            id: "NS-012".to_string(),
            name: "Firewall Default Deny Policy".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::Critical,
            description: "Verifies firewall has default deny policy for incoming connections".to_string(),
            references: vec![],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.4.6".to_string(),
                    title: "Ensure default deny firewall policy".to_string(),
                },
            ],
            run: check_firewall_default_deny,
        },
    ]);

    // Register Unix-specific checks
    #[cfg(unix)]
    register_unix_checks(checks);
}
 
#[cfg(unix)]
fn register_unix_checks(checks: &mut Vec<Check>) {
    checks.extend(vec![
        Check {
            id: "NS-005".to_string(),
            name: "SSH Hardening".to_string(),
            category: CheckCategory::NetworkSecurity,
            severity: Severity::Critical,
            description: "Checks SSH daemon configuration for security best practices".to_string(),
            references: vec![
                Reference {
                    title: "SSH Hardening Guide".to_string(),
                    url: "https://www.ssh.com/ssh/hardening/".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.4.2".to_string(),
                    title: "Ensure SSH is hardened".to_string(),
                },
            ],
            run: check_ssh_hardening,
        },
    ]);
}
 
fn check_nftables(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut nftables_active = false;
    let mut has_rules = false;
    let mut default_deny = false;
    
    // Check if nftables is installed
    if !command_exists("nft") {
        evidence.push("nftables not installed".to_string());
        return Ok(CheckResult {
            status: CheckStatus::Fail,
            evidence: Some(evidence.join("\n")),
            metadata: [].into(),
        });
    }
    evidence.push("nftables binary found".to_string());
    
    // Check if nftables service is active
    if let Ok(output) = std::process::Command::new("systemctl")
        .args(["is-active", "nftables"])
        .output()
    {
        let status = String::from_utf8_lossy(&output.stdout).trim().to_string();
        evidence.push(format!("nftables service: {}", status));
        nftables_active = status == "active";
    }
    
    // Check nftables rules
    if let Ok(output) = std::process::Command::new("nft")
        .args(["list", "ruleset"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !stdout.trim().is_empty() {
            has_rules = true;
            evidence.push("nftables ruleset:".to_string());
            evidence.push(stdout.to_string());
            
            // Check for default deny policy
            if stdout.contains("drop") || stdout.contains("reject") {
                default_deny = true;
            }
        } else {
            evidence.push("No nftables rules configured".to_string());
        }
    }
    
    // Check for legacy iptables
    let iptables_active = check_iptables_legacy();
    if iptables_active {
        evidence.push("WARNING: Legacy iptables also active".to_string());
    }
    
    Ok(CheckResult {
        status: if nftables_active && has_rules && default_deny { CheckStatus::Pass } else if nftables_active { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("active".to_string(), serde_json::json!(nftables_active)),
            ("has_rules".to_string(), serde_json::json!(has_rules)),
            ("default_deny".to_string(), serde_json::json!(default_deny)),
        ].into(),
    })
}

fn check_iptables_legacy() -> bool {
    if let Ok(output) = std::process::Command::new("iptables")
        .args(["-L", "-n"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        return stdout.lines().count() > 8; // More than default chains
    }
    false
}

fn check_wireguard(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut configured = false;
    let mut active_tunnels = 0;
    
    // Check if wireguard tools installed
    if !command_exists("wg") && !command_exists("wg-quick") {
        evidence.push("WireGuard tools not installed".to_string());
        return Ok(CheckResult {
            status: CheckStatus::Warn,
            evidence: Some(evidence.join("\n")),
            metadata: [].into(),
        });
    }
    evidence.push("WireGuard tools installed".to_string());
    
    // Check kernel module
    if Path::new("/sys/module/wireguard").exists() {
        evidence.push("WireGuard kernel module loaded".to_string());
    } else {
        evidence.push("WireGuard kernel module not loaded".to_string());
    }
    
    // Check for configuration files
    let config_dirs = ["/etc/wireguard", "/usr/local/etc/wireguard"];
    for dir in &config_dirs {
        if Path::new(dir).exists() {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().map_or(false, |ext| ext == "conf") {
                        configured = true;
                        evidence.push(format!("Config found: {}", path.display()));
                        
                        // Check if interface is up
                        let iface = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                        if let Ok(output) = std::process::Command::new("wg")
                            .args(["show", iface])
                            .output()
                        {
                            if output.status.success() {
                                active_tunnels += 1;
                                evidence.push(format!("Interface {}: ACTIVE", iface));
                            }
                        }
                    }
                }
            }
        }
    }
    
    // Show active tunnels
    if let Ok(output) = std::process::Command::new("wg")
        .args(["show", "all"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !stdout.trim().is_empty() {
            evidence.push("Active tunnels:".to_string());
            evidence.push(stdout.to_string());
        }
    }
    
    evidence.push(format!("Configured interfaces: {}", if configured { "Yes" } else { "No" }));
    evidence.push(format!("Active tunnels: {}", active_tunnels));
    
    Ok(CheckResult {
        status: if configured && active_tunnels > 0 { CheckStatus::Pass } else if configured { CheckStatus::Warn } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("configured".to_string(), serde_json::json!(configured)),
            ("active_tunnels".to_string(), serde_json::json!(active_tunnels)),
        ].into(),
    })
}

fn check_doh_dot(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut encrypted_dns = false;
    
    // Check systemd-resolved
    if Path::new("/run/systemd/resolve/stub-resolv.conf").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/systemd/resolved.conf") {
            if content.contains("DNSOverTLS=yes") || content.contains("DNSOverTLS=opportunistic") {
                evidence.push("systemd-resolved: DoT enabled".to_string());
                encrypted_dns = true;
            }
            if content.contains("DNSOverHTTPS=yes") || content.contains("DNSOverHTTPS=opportunistic") {
                evidence.push("systemd-resolved: DoH enabled".to_string());
                encrypted_dns = true;
            }
            if content.contains("DNS=") {
                evidence.push("systemd-resolved: Custom DNS servers configured".to_string());
            }
        }
        
        // Check resolved status
        if let Ok(output) = std::process::Command::new("resolvectl")
            .args(["status"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            evidence.push("resolvectl status:".to_string());
            evidence.push(stdout.to_string());
        }
    }
    
    // Check unbound
    if Path::new("/etc/unbound/unbound.conf").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/unbound/unbound.conf") {
            if content.contains("tls-upstream: yes") || content.contains("doh-upstream:") {
                evidence.push("unbound: DoT/DoH enabled".to_string());
                encrypted_dns = true;
            }
        }
    }
    
    // Check dnsmasq
    if Path::new("/etc/dnsmasq.conf").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/dnsmasq.conf") {
            if content.contains("server=") && (content.contains("#") || content.contains("tls")) {
                evidence.push("dnsmasq: Upstream servers configured".to_string());
            }
        }
    }
    
    // Check /etc/resolv.conf
    if let Ok(content) = std::fs::read_to_string("/etc/resolv.conf") {
        evidence.push("/etc/resolv.conf:".to_string());
        evidence.push(content);
    }
    
    Ok(CheckResult {
        status: if encrypted_dns { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("encrypted_dns".to_string(), serde_json::json!(encrypted_dns))].into(),
    })
}

fn check_cert_pinning(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut pinning_found = false;
    
    // Check for certificate pinning in common applications
    let apps_to_check = [
        ("/usr/bin/curl", "curl"),
        ("/usr/bin/wget", "wget"),
        ("/usr/bin/git", "git"),
        ("/usr/bin/apt", "apt"),
        ("/usr/bin/dnf", "dnf"),
        ("/usr/bin/pacman", "pacman"),
    ];
    
    for (path, name) in &apps_to_check {
        if Path::new(path).exists() {
            // Check for pinned certificates in config
            let config_paths = [
                format!("/etc/{}/config", name),
                format!("~/.config/{}/config", name),
                format!("/etc/{}/{}.conf", name, name),
            ];
            
            for config_path in &config_paths {
                if let Ok(content) = std::fs::read_to_string(config_path) {
                    if content.contains("pin") || content.contains("fingerprint") || content.contains("pubkey") {
                        evidence.push(format!("{}: Possible certificate pinning in {}", name, config_path));
                        pinning_found = true;
                    }
                }
            }
            
            // Check if binary was compiled with pinning support
            if let Ok(output) = std::process::Command::new("strings")
                .args([path])
                .output()
            {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if stdout.contains("pinning") || stdout.contains("certificate pin") {
                    evidence.push(format!("{}: Certificate pinning strings found in binary", name));
                    pinning_found = true;
                }
            }
        }
    }
    
    // Check for CA bundle
    let ca_bundles = [
        "/etc/ssl/certs/ca-certificates.crt",
        "/etc/pki/tls/certs/ca-bundle.crt",
        "/etc/ssl/cert.pem",
    ];
    
    for bundle in &ca_bundles {
        if Path::new(bundle).exists() {
            evidence.push(format!("CA bundle found: {}", bundle));
            break;
        }
    }
    
    // Check OpenSSL config
    if Path::new("/etc/ssl/openssl.cnf").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/ssl/openssl.cnf") {
            if content.contains("verify") || content.contains("pin") {
                evidence.push("OpenSSL config: Verification settings found".to_string());
            }
        }
    }
    
    Ok(CheckResult {
        status: if pinning_found { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("pinning_found".to_string(), serde_json::json!(pinning_found))].into(),
    })
}

fn check_ssh_hardening(ctx: &mut AuditContext) -> Result<CheckResult> {
    #[cfg(not(unix))]
    {
        return Ok(CheckResult {
            status: CheckStatus::Skip,
            evidence: Some("SSH hardening check skipped on non-Unix systems".to_string()),
            metadata: [].into(),
        });
    }
    let mut evidence = Vec::new();
    let mut issues = Vec::new();
    
    let sshd_config = Path::new("/etc/ssh/sshd_config");
    if !sshd_config.exists() {
        evidence.push("SSH daemon config not found".to_string());
        return Ok(CheckResult {
            status: CheckStatus::Warn,
            evidence: Some(evidence.join("\n")),
            metadata: [].into(),
        });
    }
    
    let content = std::fs::read_to_string(sshd_config).unwrap_or_default();
    
    // Define security checks
    let checks = [
        ("PermitRootLogin", "no", "Root login should be disabled"),
        ("PasswordAuthentication", "no", "Password auth should be disabled"),
        ("PubkeyAuthentication", "yes", "Public key auth should be enabled"),
        ("PermitEmptyPasswords", "no", "Empty passwords should be disabled"),
        ("ChallengeResponseAuthentication", "no", "Challenge response should be disabled"),
        ("UsePAM", "yes", "PAM should be enabled"),
        ("X11Forwarding", "no", "X11 forwarding should be disabled"),
        ("PrintMotd", "no", "MOTD should be disabled"),
        ("ClientAliveInterval", "300", "Client alive interval should be set"),
        ("ClientAliveCountMax", "2", "Client alive count max should be low"),
        ("LoginGraceTime", "60", "Login grace time should be short"),
        ("MaxAuthTries", "3", "Max auth tries should be limited"),
        ("MaxSessions", "2", "Max sessions should be limited"),
        ("Protocol", "2", "Protocol 2 only"),
        ("Ciphers", "chacha20-poly1305@openssh.com,aes256-gcm@openssh.com,aes128-gcm@openssh.com", "Strong ciphers only"),
        ("MACs", "hmac-sha2-512-etm@openssh.com,hmac-sha2-256-etm@openssh.com,umac-128-etm@openssh.com", "Strong MACs only"),
        ("KexAlgorithms", "curve25519-sha256,curve25519-sha256@libssh.org,diffie-hellman-group16-sha512", "Strong KEX only"),
        ("HostKeyAlgorithms", "ssh-ed25519,ssh-rsa,rsa-sha2-512,rsa-sha2-256", "Strong host key algorithms"),
        ("PermitUserEnvironment", "no", "User environment should not be permitted"),
        ("AllowAgentForwarding", "no", "Agent forwarding should be disabled"),
        ("AllowTcpForwarding", "no", "TCP forwarding should be disabled"),
        ("PermitTunnel", "no", "Tunneling should be disabled"),
        ("DebianBanner", "no", "Debian banner should be disabled"),
        ("Banner", "/etc/ssh/banner", "Banner should be set"),
    ];
    
    for (key, expected, desc) in &checks {
        let found = extract_ssh_config(&content, key);
        let status = match found.as_deref() {
            Some(val) if val == *expected => "OK",
            Some(val) => {
                issues.push(format!("{}: {} (expected: {}, got: {})", desc, key, expected, val));
                "FAIL"
            }
            None => {
                issues.push(format!("{}: {} not set (expected: {})", desc, key, expected));
                "MISSING"
            }
        };
        evidence.push(format!("{}: {} [{}]", key, found.unwrap_or_else(|| "NOT SET".to_string()), status));
    }
    
    // Check SSH host keys
    let host_keys = [
        "/etc/ssh/ssh_host_ed25519_key",
        "/etc/ssh/ssh_host_rsa_key",
        "/etc/ssh/ssh_host_ecdsa_key",
    ];
    
    for key in &host_keys {
        if Path::new(key).exists() {
            let perms = std::fs::metadata(key).map(|m| m.permissions()).ok();
            if let Some(p) = perms {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    let mode = p.mode() & 0o777;
                    if mode != 0o600 {
                        issues.push(format!("{}: Incorrect permissions ({:o})", key, mode));
                    }
                }
                #[cfg(not(unix))]
                {
                    // On non-Unix, we can't check permissions
                    evidence.push(format!("{}: Permissions check skipped on non-Unix", key));
                }
            }
            evidence.push(format!("Host key exists: {}", key));
        } else {
            evidence.push(format!("Host key missing: {}", key));
        }
    }
    
    // Check for authorized_keys files with restrictive permissions
    if let Ok(output) = std::process::Command::new("find")
        .args(["/home", "-name", "authorized_keys", "-type", "f"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            if let Ok(meta) = std::fs::metadata(line) {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    let mode = meta.permissions().mode() & 0o777;
                    if mode != 0o600 {
                        issues.push(format!("{}: Incorrect permissions ({:o})", line, mode));
                    }
                }
                #[cfg(not(unix))]
                {
                    evidence.push(format!("{}: Permissions check skipped on non-Unix", line));
                }
            }
        }
    }
    
    let status = if issues.is_empty() {
        CheckStatus::Pass
    } else if issues.len() <= 3 {
        CheckStatus::Warn
    } else {
        CheckStatus::Fail
    };
    
    if !issues.is_empty() {
        evidence.push("\nIssues found:".to_string());
        evidence.extend(issues);
    }
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [("issues_count".to_string(), serde_json::json!(issues.len()))].into(),
    })
}

fn extract_ssh_config(content: &str, key: &str) -> Option<String> {
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
            if k.eq_ignore_ascii_case(key) {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn check_tls_config(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut issues = Vec::new();
    
    // Check system-wide crypto policy
    let crypto_policies = [
        "/etc/crypto-policies/back-ends/openssl.config",
        "/etc/crypto-policies/back-ends/gnutls.config",
        "/etc/crypto-policies/back-ends/opensshserver.config",
        "/etc/crypto-policies/back-ends/opensshclient.config",
    ];
    
    for policy in &crypto_policies {
        if Path::new(policy).exists() {
            if let Ok(content) = std::fs::read_to_string(policy) {
                evidence.push(format!("{}:\n{}", policy, content));
                
                // Check for weak ciphers
                if content.contains("DES") || content.contains("RC4") || content.contains("MD5") || content.contains("SSLv3") || content.contains("TLSv1.0") || content.contains("TLSv1.1") {
                    issues.push(format!("{}: Weak algorithms found", policy));
                }
            }
        }
    }
    
    // Check OpenSSL config
    if Path::new("/etc/ssl/openssl.cnf").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/ssl/openssl.cnf") {
            evidence.push("/etc/ssl/openssl.cnf:".to_string());
            if content.contains("MinProtocol = TLSv1.2") || content.contains("MinProtocol = TLSv1.3") {
                evidence.push("  Minimum TLS version: 1.2+".to_string());
            } else {
                issues.push("OpenSSL: Minimum TLS version not enforced".to_string());
            }
        }
    }
    
    // Check Java crypto policy
    let java_security = [
        "/etc/java/security/java.security",
        "/usr/lib/jvm/default-java/conf/security/java.security",
    ];
    
    for js in &java_security {
        if Path::new(js).exists() {
            if let Ok(content) = std::fs::read_to_string(js) {
                if content.contains("jdk.tls.disabledAlgorithms") {
                    evidence.push(format!("{} has disabled algorithms configured", js));
                }
            }
        }
    }
    
    // Test TLS with openssl if available
    if command_exists("openssl") {
        let test_sites = ["google.com:443", "github.com:443"];
        for site in &test_sites {
            if let Ok(output) = std::process::Command::new("openssl")
                .args(["s_client", "-connect", site, "-tls1_2", "-brief"])
                .output()
            {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if stdout.contains("TLSv1.3") || stdout.contains("TLSv1.2") {
                    evidence.push(format!("{} supports TLS 1.2+", site));
                }
            }
        }
    }
    
    let status = if issues.is_empty() { CheckStatus::Pass } else { CheckStatus::Warn };
    
    let issues_count = issues.len();
    if !issues.is_empty() {
        evidence.push("\nIssues:".to_string());
        evidence.extend(issues);
    }
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [("issues_count".to_string(), serde_json::json!(issues_count))].into(),
    })
}

fn check_open_ports(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut suspicious_ports = Vec::new();
    
    // Use ss to get listening ports
    if let Ok(output) = std::process::Command::new("ss")
        .args(["-tulpn"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        evidence.push("Listening ports (ss -tulpn):".to_string());
        evidence.push(stdout.to_string());
        
        // Parse for suspicious ports
        for line in stdout.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 5 {
                let local_addr = parts[4];
                if let Some(port_str) = local_addr.rsplit(':').next() {
                    if let Ok(port) = port_str.parse::<u16>() {
                        // Check for commonly dangerous ports
                        let dangerous_ports = [21, 23, 135, 139, 445, 1433, 3306, 3389, 5432, 5900, 6379, 27017];
                        if dangerous_ports.contains(&port) {
                            suspicious_ports.push(format!("Port {}: Potentially dangerous service", port));
                        }
                        
                        // Check for high ports that might be unexpected
                        if port > 10000 && port < 20000 {
                            suspicious_ports.push(format!("Port {}: High port, verify necessity", port));
                        }
                    }
                }
            }
        }
    }
    
    // Also check with netstat as fallback
    if command_exists("netstat") {
        if let Ok(output) = std::process::Command::new("netstat")
            .args(["-tulpn"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if !stdout.trim().is_empty() {
                evidence.push("netstat output:".to_string());
                evidence.push(stdout.to_string());
            }
        }
    }
    
    // Check for listening on all interfaces (0.0.0.0 or ::)
    let all_interfaces = suspicious_ports.iter().filter(|s| s.contains("0.0.0.0") || s.contains(":::")).count();
    
    let status = if suspicious_ports.is_empty() {
        CheckStatus::Pass
    } else if suspicious_ports.len() <= 2 {
        CheckStatus::Warn
    } else {
        CheckStatus::Fail
    };
    
    let suspicious_count = suspicious_ports.len();
    if !suspicious_ports.is_empty() {
        evidence.push("\nSuspicious ports:".to_string());
        evidence.extend(suspicious_ports);
    }
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("suspicious_count".to_string(), serde_json::json!(suspicious_count)),
            ("all_interfaces".to_string(), serde_json::json!(all_interfaces)),
        ].into(),
    })
}

fn check_network_namespaces(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut namespaces = 0;
    
    // List network namespaces
    if let Ok(output) = std::process::Command::new("ip")
        .args(["netns", "list"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        evidence.push("Network namespaces:".to_string());
        evidence.push(stdout.to_string());
        namespaces = stdout.lines().count();
    }
    
    // Check for container runtimes using network namespaces
    let container_runtimes = ["docker", "containerd", "crio", "podman"];
    for runtime in &container_runtimes {
        if command_exists(runtime) {
            evidence.push(format!("Container runtime found: {}", runtime));
        }
    }
    
    // Check /var/run/netns
    if Path::new("/var/run/netns").exists() {
        if let Ok(entries) = std::fs::read_dir("/var/run/netns") {
            let count = entries.flatten().count();
            evidence.push(format!("/var/run/netns entries: {}", count));
        }
    }
    
    Ok(CheckResult {
        status: CheckStatus::Pass, // Informational
        evidence: Some(evidence.join("\n")),
        metadata: [("namespaces_count".to_string(), serde_json::json!(namespaces))].into(),
    })
}

fn check_ipv6_security(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut issues = Vec::new();
    
    // Check IPv6 sysctl settings
    let ipv6_settings = [
        ("net.ipv6.conf.all.accept_ra", "0", "Accept router advertisements"),
        ("net.ipv6.conf.all.accept_redirects", "0", "Accept redirects"),
        ("net.ipv6.conf.all.autoconf", "0", "Stateless autoconfig"),
        ("net.ipv6.conf.all.dad_transmits", "1", "DAD transmits"),
        ("net.ipv6.conf.all.max_addresses", "16", "Max addresses"),
        ("net.ipv6.conf.default.accept_ra", "0", "Default accept RA"),
        ("net.ipv6.conf.default.accept_redirects", "0", "Default accept redirects"),
        ("net.ipv6.conf.default.autoconf", "0", "Default autoconf"),
    ];
    
    for (key, expected, desc) in &ipv6_settings {
        let path = format!("/proc/sys/{}", key.replace('.', "/"));
        let value = read_file_safe(Path::new(&path))
            .unwrap_or_else(|| "unknown".to_string())
            .trim()
            .to_string();
        
        evidence.push(format!("{} = {} ({})", key, value, desc));
        
        if value != *expected {
            issues.push(format!("{}: expected {}, got {}", desc, expected, value));
        }
    }
    
    // Check for IPv6 privacy extensions
    let privacy = read_file_safe(Path::new("/proc/sys/net/ipv6/conf/all/use_tempaddr"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("IPv6 privacy extensions (use_tempaddr): {}", privacy));
    if privacy != "2" {
        issues.push("IPv6 privacy extensions not fully enabled".to_string());
    }
    
    // Check if IPv6 is disabled
    let ipv6_disabled = read_file_safe(Path::new("/proc/sys/net/ipv6/conf/all/disable_ipv6"))
        .unwrap_or_else(|| "0".to_string())
        .trim()
        .to_string();
    evidence.push(format!("IPv6 disabled: {}", ipv6_disabled));
    
    // Check ip6tables
    if command_exists("ip6tables") {
        if let Ok(output) = std::process::Command::new("ip6tables")
            .args(["-L", "-n"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.lines().count() > 8 {
                evidence.push("ip6tables rules configured".to_string());
            } else {
                issues.push("No ip6tables rules configured".to_string());
            }
        }
    }
    
    let status = if issues.is_empty() { CheckStatus::Pass } else if issues.len() <= 2 { CheckStatus::Warn } else { CheckStatus::Fail };
    
    let issues_count = issues.len();
    if !issues.is_empty() {
        evidence.push("\nIssues:".to_string());
        evidence.extend(issues);
    }
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [("issues_count".to_string(), serde_json::json!(issues_count))].into(),
    })
}

fn check_nts(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut nts_configured = false;
    
    // Check chrony
    if Path::new("/etc/chrony/chrony.conf").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/chrony/chrony.conf") {
            if content.contains("nts") || content.contains("NTS") {
                evidence.push("chrony: NTS configured".to_string());
                nts_configured = true;
            }
            evidence.push("chrony.conf:".to_string());
            evidence.push(content);
        }
    }
    
    // Check systemd-timesyncd
    if Path::new("/etc/systemd/timesyncd.conf").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/systemd/timesyncd.conf") {
            if content.contains("NTS=") {
                evidence.push("systemd-timesyncd: NTS configured".to_string());
                nts_configured = true;
            }
            evidence.push("timesyncd.conf:".to_string());
            evidence.push(content);
        }
    }
    
    // Check ntpd
    if Path::new("/etc/ntp.conf").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/ntp.conf") {
            if content.contains("nts") {
                evidence.push("ntpd: NTS configured".to_string());
                nts_configured = true;
            }
            evidence.push("ntp.conf:".to_string());
            evidence.push(content);
        }
    }
    
    // Check chrony status
    if command_exists("chronyc") {
        if let Ok(output) = std::process::Command::new("chronyc")
            .args(["sources", "-v"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            evidence.push("chronyc sources:".to_string());
            evidence.push(stdout.to_string());
        }
    }
    
    Ok(CheckResult {
        status: if nts_configured { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("nts_configured".to_string(), serde_json::json!(nts_configured))].into(),
    })
}

fn check_tcpip_hardening(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut issues = Vec::new();
    
    let tcpip_settings = [
        ("net.ipv4.tcp_syncookies", "1", "TCP SYN cookies"),
        ("net.ipv4.tcp_synack_retries", "2", "SYN-ACK retries"),
        ("net.ipv4.tcp_syn_retries", "3", "SYN retries"),
        ("net.ipv4.tcp_max_syn_backlog", "4096", "Max SYN backlog"),
        ("net.ipv4.tcp_rfc1337", "1", "RFC 1337 (TIME-WAIT assassination)"),
        ("net.ipv4.conf.all.rp_filter", "1", "Reverse path filtering (all)"),
        ("net.ipv4.conf.default.rp_filter", "1", "Reverse path filtering (default)"),
        ("net.ipv4.conf.all.accept_source_route", "0", "Accept source route (all)"),
        ("net.ipv4.conf.default.accept_source_route", "0", "Accept source route (default)"),
        ("net.ipv4.conf.all.accept_redirects", "0", "Accept redirects (all)"),
        ("net.ipv4.conf.default.accept_redirects", "0", "Accept redirects (default)"),
        ("net.ipv4.conf.all.secure_redirects", "0", "Secure redirects (all)"),
        ("net.ipv4.conf.default.secure_redirects", "0", "Secure redirects (default)"),
        ("net.ipv4.conf.all.send_redirects", "0", "Send redirects (all)"),
        ("net.ipv4.conf.default.send_redirects", "0", "Send redirects (default)"),
        ("net.ipv4.conf.all.log_martians", "1", "Log martians (all)"),
        ("net.ipv4.conf.default.log_martians", "1", "Log martians (default)"),
        ("net.ipv4.icmp_echo_ignore_broadcasts", "1", "Ignore broadcast pings"),
        ("net.ipv4.icmp_ignore_bogus_error_responses", "1", "Ignore bogus ICMP errors"),
        ("net.ipv4.icmp_ratelimit", "1000", "ICMP rate limit"),
        ("net.ipv4.tcp_timestamps", "0", "TCP timestamps (disable for privacy)"),
        ("net.ipv4.tcp_sack", "1", "TCP SACK"),
        ("net.ipv4.tcp_fack", "1", "TCP FACK"),
        ("net.ipv4.tcp_window_scaling", "1", "TCP window scaling"),
    ];
    
    for (key, expected, desc) in &tcpip_settings {
        let path = format!("/proc/sys/{}", key.replace('.', "/"));
        let value = read_file_safe(Path::new(&path))
            .unwrap_or_else(|| "unknown".to_string())
            .trim()
            .to_string();
        
        evidence.push(format!("{} = {} ({})", key, value, desc));
        
        if value != *expected {
            issues.push(format!("{}: expected {}, got {}", desc, expected, value));
        }
    }
    
    // Check for TCP congestion control
    let cc = read_file_safe(Path::new("/proc/sys/net/ipv4/tcp_congestion_control"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("TCP congestion control: {}", cc));
    if !["bbr", "cubic", "bbr2"].contains(&cc.as_str()) {
        issues.push(format!("TCP congestion control not optimal: {}", cc));
    }
    
    let status = if issues.is_empty() { CheckStatus::Pass } else if issues.len() <= 3 { CheckStatus::Warn } else { CheckStatus::Fail };
    
    let issues_count = issues.len();
    if !issues.is_empty() {
        evidence.push("\nIssues:".to_string());
        evidence.extend(issues);
    }
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [("issues_count".to_string(), serde_json::json!(issues_count))].into(),
    })
}

fn check_firewall_default_deny(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut default_deny = false;
    
    // Check nftables
    if command_exists("nft") {
        if let Ok(output) = std::process::Command::new("nft")
            .args(["list", "ruleset"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.contains("type filter hook input priority 0; policy drop") 
                || stdout.contains("policy drop") 
                || stdout.contains("drop") && stdout.contains("hook input") {
                evidence.push("nftables: Default deny policy on input chain".to_string());
                default_deny = true;
            } else {
                evidence.push("nftables: No default deny policy detected".to_string());
            }
        }
    }
    
    // Check iptables (legacy)
    if command_exists("iptables") {
        if let Ok(output) = std::process::Command::new("iptables")
            .args(["-L", "INPUT", "-n"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.contains("DROP") || stdout.contains("REJECT") {
                evidence.push("iptables: DROP/REJECT rules in INPUT chain".to_string());
                default_deny = true;
            }
        }
    }
    
    // Check firewalld
    if command_exists("firewall-cmd") {
        if let Ok(output) = std::process::Command::new("firewall-cmd")
            .args(["--get-default-zone"])
            .output()
        {
            let zone = String::from_utf8_lossy(&output.stdout).trim().to_string();
            evidence.push(format!("firewalld default zone: {}", zone));
            
            if let Ok(output) = std::process::Command::new("firewall-cmd")
                .args(["--zone", &zone, "--list-all"])
                .output()
            {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if stdout.contains("target: DROP") || stdout.contains("target: REJECT") {
                    evidence.push("firewalld: Default deny target".to_string());
                    default_deny = true;
                }
            }
        }
    }
    
    // Check ufw
    if command_exists("ufw") {
        if let Ok(output) = std::process::Command::new("ufw")
            .args(["status", "verbose"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.contains("Default: deny") || stdout.contains("Default: reject") {
                evidence.push("ufw: Default deny policy".to_string());
                default_deny = true;
            }
        }
    }
    
    Ok(CheckResult {
        status: if default_deny { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [("default_deny".to_string(), serde_json::json!(default_deny))].into(),
    })
}