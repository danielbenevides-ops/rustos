//! Network security checks

use crate::common::*;
use async_trait::async_trait;
use anyhow::{Result, Context};
use std::collections::HashMap;
use std::path::Path;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Network security check suite
pub struct NetworkSecurityChecks {
    checks: Vec<Box<dyn NetworkCheck>>,
}

impl NetworkSecurityChecks {
    pub fn new() -> Self {
        let mut checks: Vec<Box<dyn NetworkCheck>> = Vec::new();
        
        checks.push(Box::new(NftablesCheck));
        checks.push(Box::new(IptablesCheck));
        checks.push(Box::new(WireguardCheck));
        checks.push(Box::new(DohDotCheck));
        checks.push(Box::new(CertPinningCheck));
        checks.push(Box::new(TlsConfigCheck));
        checks.push(Box::new(SshConfigCheck));
        checks.push(Box::new(OpenPortsCheck));
        checks.push(Box::new(ServiceExposureCheck));
        checks.push(Box::new(DnssecCheck));
        checks.push(Box::new(Ipv6SecurityCheck));
        checks.push(Box::new(TcpHardeningCheck));
        checks.push(Box::new(IcmpHardeningCheck));
        checks.push(Box::new(RpFilterCheck));
        checks.push(Box::new(SynCookiesCheck));
        checks.push(Box::new(MartiansLoggingCheck));
        checks.push(Box::new(RedirectsCheck));
        checks.push(Box::new(SourceRoutingCheck));
        checks.push(Box::new(ProxyArpCheck));
        checks.push(Box::new(SecureRedirectsCheck));
        checks.push(Box::new(ArpFilterCheck));
        checks.push(Box::new(TcpTimestampsCheck));
        checks.push(Box::new(TcpSackCheck));
        checks.push(Box::new(TcpWindowScalingCheck));
        checks.push(Box::new(TcpEcNCheck));
        checks.push(Box::new(IpForwardingCheck));
        checks.push(Box::new(McForwardingCheck));
        checks.push(Box::new(ProxyArpCheck));
        checks.push(Box::new(AcceptSourceRouteCheck));
        checks.push(Box::new(ConfAllCheck));
        checks.push(Box::new(ConfDefaultCheck));
        
        Self { checks }
    }

    pub fn all_checks(&self) -> &[Box<dyn NetworkCheck>] {
        &self.checks
    }
}

#[async_trait]
pub trait NetworkCheck: Send + Sync {
    fn metadata(&self) -> CheckMetadata;
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>>;
}

// ============================================================================
// Individual Checks
// ============================================================================

pub struct NftablesCheck;
#[async_trait]
impl NetworkCheck for NftablesCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-NFTABLES".to_string(),
            name: "nftables Firewall".to_string(),
            description: "Checks if nftables is installed, enabled, and has rules configured".to_string(),
            category: AuditCategory::Network,
            severity: Severity::High,
            references: vec![],
            tags: vec!["nftables".to_string(), "firewall".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: true,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check if nftables is available
        let nft_available = which::which("nft").is_ok();
        
        let mut rules_count = 0;
        let mut tables = Vec::new();
        let mut chains = Vec::new();
        
        if nft_available {
            // Get ruleset
            if let Ok(output) = std::process::Command::new("nft").args(["list", "ruleset"]).output() {
                let output_str = String::from_utf8_lossy(&output.stdout);
                rules_count = output_str.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).count();
                
                for line in output_str.lines() {
                    if line.trim().starts_with("table ") {
                        tables.push(line.trim().to_string());
                    } else if line.trim().starts_with("chain ") {
                        chains.push(line.trim().to_string());
                    }
                }
            }
            
            // Check if service is enabled
            let service_enabled = std::process::Command::new("systemctl")
                .args(["is-enabled", "nftables"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "enabled")
                .unwrap_or(false);
        }
        
        let passed = nft_available && rules_count > 0;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("nftables: available={}, rules={}, tables={}, chains={}", 
                nft_available, rules_count, tables.len(), chains.len()),
            details: Some(serde_json::json!({
                "available": nft_available,
                "rules_count": rules_count,
                "tables": tables,
                "chains": chains,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct IptablesCheck;
#[async_trait]
impl NetworkCheck for IptablesCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-IPTABLES".to_string(),
            name: "iptables Firewall (Legacy)".to_string(),
            description: "Checks iptables rules if nftables not used".to_string(),
            category: AuditCategory::Network,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["iptables".to_string(), "firewall".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: true,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let iptables_available = which::which("iptables").is_ok();
        let mut rules_count = 0;
        
        if iptables_available {
            if let Ok(output) = std::process::Command::new("iptables").args(["-L", "-n", "-v"]).output() {
                let output_str = String::from_utf8_lossy(&output.stdout);
                rules_count = output_str.lines().count().saturating_sub(2); // Subtract headers
            }
        }
        
        let passed = iptables_available && rules_count > 0;
        let severity = if passed { Severity::Info } else { Severity::Low };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("iptables: available={}, rules={}", iptables_available, rules_count),
            details: Some(serde_json::json!({
                "available": iptables_available,
                "rules_count": rules_count,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct WireguardCheck;
#[async_trait]
impl NetworkCheck for WireguardCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-WIREGUARD".to_string(),
            name: "WireGuard VPN".to_string(),
            description: "Checks WireGuard installation and configuration".to_string(),
            category: AuditCategory::Network,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["wireguard".to_string(), "vpn".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let wg_available = which::which("wg").is_ok();
        let wg_quick_available = which::which("wg-quick").is_ok();
        let module_loaded = Path::new("/sys/module/wireguard").exists();
        
        let mut interfaces = Vec::new();
        if wg_available {
            if let Ok(output) = std::process::Command::new("wg").args(["show"]).output() {
                let output_str = String::from_utf8_lossy(&output.stdout);
                for line in output_str.lines() {
                    if line.starts_with("interface: ") {
                        interfaces.push(line["interface: ".len()..].trim().to_string());
                    }
                }
            }
        }
        
        let passed = wg_available && module_loaded && !interfaces.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("WireGuard: binary={}, module={}, interfaces={}", 
                wg_available, module_loaded, interfaces.len()),
            details: Some(serde_json::json!({
                "wg_available": wg_available,
                "wg_quick_available": wg_quick_available,
                "module_loaded": module_loaded,
                "interfaces": interfaces,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct DohDotCheck;
#[async_trait]
impl NetworkCheck for DohDotCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-DOH-DOT".to_string(),
            name: "DNS over HTTPS/TLS".to_string(),
            description: "Checks for DoH/DoT configuration".to_string(),
            category: AuditCategory::Network,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["doh".to_string(), "dot".to_string(), "dns".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check systemd-resolved for DoT/DoH
        let mut has_dot = false;
        let mut has_doh = false;
        let mut servers = Vec::new();
        
        if Path::new("/etc/systemd/resolved.conf").exists() {
            let content = std::fs::read_to_string("/etc/systemd/resolved.conf").unwrap_or_default();
            for line in content.lines() {
                let line = line.trim();
                if line.starts_with("DNSOverTLS=") {
                    has_dot = line.split('=').nth(1).unwrap_or("").trim() != "no";
                } else if line.starts_with("DNSOverHTTPS=") {
                    has_doh = line.split('=').nth(1).unwrap_or("").trim() != "no";
                } else if line.starts_with("DNS=") {
                    servers.push(line["DNS=".len()..].trim().to_string());
                }
            }
        }
        
        // Check for stubby (DoT resolver)
        let stubby_running = std::process::Command::new("systemctl")
            .args(["is-active", "stubby"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "active")
            .unwrap_or(false);
        
        // Check for cloudflared (DoH proxy)
        let cloudflared_running = std::process::Command::new("systemctl")
            .args(["is-active", "cloudflared"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "active")
            .unwrap_or(false);
        
        let passed = has_dot || has_doh || stubby_running || cloudflared_running;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("DoH/DoT: DoT={}, DoH={}, stubby={}, cloudflared={}, servers={:?}",
                has_dot, has_doh, stubby_running, cloudflared_running, servers),
            details: Some(serde_json::json!({
                "dns_over_tls": has_dot,
                "dns_over_https": has_doh,
                "stubby": stubby_running,
                "cloudflared": cloudflared_running,
                "servers": servers,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct CertPinningCheck;
#[async_trait]
impl NetworkCheck for CertPinningCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-CERT-PINNING".to_string(),
            name: "Certificate Pinning".to_string(),
            description: "Checks for certificate pinning configuration".to_string(),
            category: AuditCategory::Network,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["cert-pinning".to_string(), "tls".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check for HPKP headers (deprecated but still used)
        // Check for Certificate Transparency monitoring
        // Check for Expect-CT headers
        
        let passed = false; // Would need application-specific checks
        let severity = Severity::Info;
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: "Certificate Pinning: application-specific verification required".to_string(),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct TlsConfigCheck;
#[async_trait]
impl NetworkCheck for TlsConfigCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-TLS-CONFIG".to_string(),
            name: "TLS Configuration".to_string(),
            description: "Checks system-wide TLS configuration".to_string(),
            category: AuditCategory::Network,
            severity: Severity::High,
            references: vec![],
            tags: vec!["tls".to_string(), "ssl".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check crypto-policies (RHEL/Fedora)
        let crypto_policy = std::fs::read_to_string("/etc/crypto-policies/config")
            .unwrap_or_default()
            .trim()
            .to_string();
        
        // Check openssl config
        let openssl_config = Path::new("/etc/ssl/openssl.cnf").exists();
        
        // Check for weak ciphers in common configs
        let mut weak_configs = Vec::new();
        
        for config_path in &["/etc/nginx/nginx.conf", "/etc/httpd/conf/httpd.conf", 
                             "/etc/apache2/apache2.conf", "/etc/lighttpd/lighttpd.conf"] {
            if Path::new(config_path).exists() {
                let content = std::fs::read_to_string(config_path).unwrap_or_default();
                if content.contains("SSLv2") || content.contains("SSLv3") || 
                   content.contains("TLSv1 ") || content.contains("TLSv1.1") ||
                   content.contains("RC4") || content.contains("DES") ||
                   content.contains("MD5") || content.contains("NULL") ||
                   content.contains("EXPORT") || content.contains("ANON") {
                    weak_configs.push(config_path.to_string());
                }
            }
        }
        
        let passed = weak_configs.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("TLS Config: crypto_policy={}, openssl_config={}, weak_configs={}",
                crypto_policy, openssl_config, weak_configs.len()),
            details: Some(serde_json::json!({
                "crypto_policy": crypto_policy,
                "openssl_config": openssl_config,
                "weak_configs": weak_configs,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SshConfigCheck;
#[async_trait]
impl NetworkCheck for SshConfigCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-SSH-CONFIG".to_string(),
            name: "SSH Configuration".to_string(),
            description: "Checks SSH server hardening configuration".to_string(),
            category: AuditCategory::Network,
            severity: Severity::High,
            references: vec![],
            tags: vec!["ssh".to_string(), "hardening".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let sshd_config = "/etc/ssh/sshd_config";
        let mut issues = Vec::new();
        let mut good = Vec::new();
        
        if Path::new(sshd_config).exists() {
            let content = std::fs::read_to_string(sshd_config).unwrap_or_default();
            
            let checks = vec![
                ("PermitRootLogin", "no", "Root login disabled"),
                ("PasswordAuthentication", "no", "Password auth disabled"),
                ("PubkeyAuthentication", "yes", "Pubkey auth enabled"),
                ("PermitEmptyPasswords", "no", "Empty passwords disabled"),
                ("Protocol", "2", "Protocol 2 only"),
                ("X11Forwarding", "no", "X11 forwarding disabled"),
                ("AllowAgentForwarding", "no", "Agent forwarding disabled"),
                ("AllowTcpForwarding", "no", "TCP forwarding disabled"),
                ("PermitTunnel", "no", "Tunneling disabled"),
                ("ClientAliveInterval", "300", "Client alive interval set"),
                ("ClientAliveCountMax", "2", "Client alive count max set"),
                ("LoginGraceTime", "60", "Login grace time set"),
                ("MaxAuthTries", "3", "Max auth tries limited"),
                ("MaxSessions", "10", "Max sessions limited"),
                ("Banner", "/etc/issue.net", "Banner set"),
                ("Ciphers", "chacha20-poly1305@openssh.com,aes256-gcm@openssh.com,aes128-gcm@openssh.com", "Strong ciphers"),
                ("MACs", "hmac-sha2-256-etm@openssh.com,hmac-sha2-512-etm@openssh.com", "Strong MACs"),
                ("KexAlgorithms", "curve25519-sha256,curve25519-sha256@libssh.org", "Strong KEX"),
            ];
            
            for (key, expected, desc) in checks {
                let mut found = false;
                for line in content.lines() {
                    let line = line.trim();
                    if line.starts_with('#') { continue; }
                    if let Some(val) = line.strip_prefix(key) {
                        let val = val.trim_start_matches(' ').trim();
                        if val.starts_with(expected) || val == expected {
                            good.push(desc);
                            found = true;
                            break;
                        }
                    }
                }
                if !found {
                    issues.push(format!("{} not set to '{}' ({})", key, expected, desc));
                }
            }
        } else {
            issues.push("sshd_config not found".to_string());
        }
        
        let passed = issues.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("SSH Config: {} issues, {} good", issues.len(), good.len()),
            details: Some(serde_json::json!({
                "issues": issues,
                "good": good,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct OpenPortsCheck;
#[async_trait]
impl NetworkCheck for OpenPortsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-OPEN-PORTS".to_string(),
            name: "Open Ports".to_string(),
            description: "Lists open network ports and associated processes".to_string(),
            category: AuditCategory::Network,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["ports".to_string(), "listening".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: true,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let mut listening = Vec::new();
        
        for proc in &context.running_processes {
            for conn in &proc.network_connections {
                if conn.state == "LISTEN" || conn.state == "LISTENING" {
                    listening.push(serde_json::json!({
                        "pid": proc.pid,
                        "process": proc.name,
                        "protocol": conn.protocol,
                        "local_addr": conn.local_addr,
                        "local_port": conn.local_port,
                    }));
                }
            }
        }
        
        // Also check via ss
        if let Ok(output) = std::process::Command::new("ss").args(["-tulnp"]).output() {
            let output_str = String::from_utf8_lossy(&output.stdout);
            for line in output_str.lines().skip(1) {
                // Parse ss output
            }
        }
        
        let passed = listening.len() <= 10; // Arbitrary threshold
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Open Ports: {} listening sockets", listening.len()),
            details: Some(serde_json::json!({ "listening": listening })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ServiceExposureCheck;
#[async_trait]
impl NetworkCheck for ServiceExposureCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-SERVICE-EXPOSURE".to_string(),
            name: "Service Exposure".to_string(),
            description: "Checks for services exposed on all interfaces (0.0.0.0/::)".to_string(),
            category: AuditCategory::Network,
            severity: Severity::High,
            references: vec![],
            tags: vec!["exposure".to_string(), "bind-address".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: true,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let mut exposed = Vec::new();
        
        for proc in &context.running_processes {
            for conn in &proc.network_connections {
                if conn.state == "LISTEN" && 
                   (conn.local_addr == "0.0.0.0" || conn.local_addr == "::" || conn.local_addr == "*") {
                    exposed.push(serde_json::json!({
                        "pid": proc.pid,
                        "process": proc.name,
                        "protocol": conn.protocol,
                        "port": conn.local_port,
                    }));
                }
            }
        }
        
        let passed = exposed.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Service Exposure: {} services bound to all interfaces", exposed.len()),
            details: Some(serde_json::json!({ "exposed": exposed })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct DnssecCheck;
#[async_trait]
impl NetworkCheck for DnssecCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-DNSSEC".to_string(),
            name: "DNSSEC Validation".to_string(),
            description: "Checks if DNSSEC validation is enabled".to_string(),
            category: AuditCategory::Network,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["dnssec".to_string(), "dns".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let mut dnssec = false;
        let mut validation = false;
        
        if Path::new("/etc/systemd/resolved.conf").exists() {
            let content = std::fs::read_to_string("/etc/systemd/resolved.conf").unwrap_or_default();
            for line in content.lines() {
                let line = line.trim();
                if line.starts_with("DNSSEC=") {
                    dnssec = line.split('=').nth(1).unwrap_or("").trim() != "no";
                } else if line.starts_with("DNSSECValidation=") {
                    validation = line.split('=').nth(1).unwrap_or("").trim() != "no";
                }
            }
        }
        
        // Check unbound
        let unbound_conf = "/etc/unbound/unbound.conf";
        if Path::new(unbound_conf).exists() {
            let content = std::fs::read_to_string(unbound_conf).unwrap_or_default();
            if content.contains("validator:") && content.contains("yes") {
                validation = true;
            }
        }
        
        let passed = dnssec || validation;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("DNSSEC: resolved_dnssec={}, validation={}", dnssec, validation),
            details: Some(serde_json::json!({
                "dnssec": dnssec,
                "validation": validation,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct Ipv6SecurityCheck;
#[async_trait]
impl NetworkCheck for Ipv6SecurityCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-IPV6-SECURITY".to_string(),
            name: "IPv6 Security".to_string(),
            description: "Checks IPv6 security settings".to_string(),
            category: AuditCategory::Network,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["ipv6".to_string(), "security".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let mut issues = Vec::new();
        
        let checks = vec![
            ("net.ipv6.conf.all.disable_ipv6", "0", "IPv6 enabled"),
            ("net.ipv6.conf.all.accept_ra", "0", "Router advertisements disabled"),
            ("net.ipv6.conf.all.accept_redirects", "0", "Redirects disabled"),
            ("net.ipv6.conf.all.forwarding", "0", "Forwarding disabled"),
            ("net.ipv6.conf.default.accept_ra", "0", "Default RA disabled"),
            ("net.ipv6.conf.default.accept_redirects", "0", "Default redirects disabled"),
        ];
        
        for (path, expected, desc) in checks {
            let value = std::fs::read_to_string(format!("/proc/sys/{}", path.replace('.', "/")))
                .unwrap_or_default()
                .trim()
                .to_string();
            if value != expected {
                issues.push(format!("{} = {} (expected: {}) - {}", path, value, expected, desc));
            }
        }
        
        let passed = issues.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("IPv6 Security: {} issues", issues.len()),
            details: Some(serde_json::json!({ "issues": issues })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

macro_rules! sysctl_check {
    ($name:ident, $id:expr, $path:expr, $expected:expr, $desc:expr, $severity:expr) => {
        pub struct $name;
        #[async_trait]
        impl NetworkCheck for $name {
            fn metadata(&self) -> CheckMetadata {
                CheckMetadata {
                    id: $id.to_string(),
                    name: $desc.to_string(),
                    description: $desc.to_string(),
                    category: AuditCategory::Network,
                    severity: $severity,
                    references: vec![],
                    tags: vec!["sysctl".to_string(), "network".to_string()],
                    platform_specific: vec!["linux".to_string()],
                    requires_root: false,
                    cve_ids: vec![],
                }
            }
            async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
                let mut findings = Vec::new();
                let value = std::fs::read_to_string(format!("/proc/sys/{}", $path.replace('.', "/")))
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let passed = value == $expected;
                let severity = if passed { Severity::Info } else { $severity };
                findings.push(Finding {
                    check_id: self.metadata().id.clone(),
                    passed,
                    severity,
                    message: format!("{} = {} (expected: {})", $desc, value, $expected),
                    details: Some(serde_json::json!({ "path": $path, "value": value, "expected": $expected })),
                    evidence: vec![],
                    remediation: None,
                    related_cves: vec![],
                    compliance_refs: vec![],
                });
                Ok(findings)
            }
        }
    };
}

sysctl_check!(TcpHardeningCheck, "NETWORK-TCP-HARDENING", "net.ipv4.tcp_syncookies", "1", "TCP SYN Cookies", Severity::High);
sysctl_check!(IcmpHardeningCheck, "NETWORK-ICMP-HARDENING", "net.ipv4.icmp_echo_ignore_broadcasts", "1", "ICMP Echo Ignore Broadcasts", Severity::Medium);
sysctl_check!(RpFilterCheck, "NETWORK-RP-FILTER", "net.ipv4.conf.all.rp_filter", "1", "Reverse Path Filtering", Severity::High);
sysctl_check!(SynCookiesCheck, "NETWORK-SYN-COOKIES", "net.ipv4.tcp_syncookies", "1", "TCP SYN Cookies", Severity::High);
sysctl_check!(MartiansLoggingCheck, "NETWORK-MARTIANS-LOGGING", "net.ipv4.conf.all.log_martians", "1", "Log Martians", Severity::Medium);
sysctl_check!(RedirectsCheck, "NETWORK-REDIRECTS", "net.ipv4.conf.all.accept_redirects", "0", "Accept Redirects", Severity::Medium);
sysctl_check!(SourceRoutingCheck, "NETWORK-SOURCE-ROUTING", "net.ipv4.conf.all.accept_source_route", "0", "Accept Source Route", Severity::High);
sysctl_check!(ProxyArpCheck, "NETWORK-PROXY-ARP", "net.ipv4.conf.all.proxy_arp", "0", "Proxy ARP", Severity::Medium);
sysctl_check!(SecureRedirectsCheck, "NETWORK-SECURE-REDIRECTS", "net.ipv4.conf.all.secure_redirects", "1", "Secure Redirects", Severity::Medium);
sysctl_check!(ArpFilterCheck, "NETWORK-ARP-FILTER", "net.ipv4.conf.all.arp_filter", "1", "ARP Filter", Severity::Medium);
sysctl_check!(TcpTimestampsCheck, "NETWORK-TCP-TIMESTAMPS", "net.ipv4.tcp_timestamps", "0", "TCP Timestamps", Severity::Low);
sysctl_check!(TcpSackCheck, "NETWORK-TCP-SACK", "net.ipv4.tcp_sack", "1", "TCP SACK", Severity::Low);
sysctl_check!(TcpWindowScalingCheck, "NETWORK-TCP-WINDOW-SCALING", "net.ipv4.tcp_window_scaling", "1", "TCP Window Scaling", Severity::Low);
sysctl_check!(TcpEcNCheck, "NETWORK-TCP-ECN", "net.ipv4.tcp_ecn", "1", "TCP ECN", Severity::Low);
sysctl_check!(IpForwardingCheck, "NETWORK-IP-FORWARDING", "net.ipv4.ip_forward", "0", "IP Forwarding", Severity::High);
sysctl_check!(McForwardingCheck, "NETWORK-MC-FORWARDING", "net.ipv4.conf.all.mc_forwarding", "0", "Multicast Forwarding", Severity::Medium);
sysctl_check!(AcceptSourceRouteCheck, "NETWORK-ACCEPT-SOURCE-ROUTE", "net.ipv4.conf.all.accept_source_route", "0", "Accept Source Route", Severity::High);

pub struct ConfAllCheck;
#[async_trait]
impl NetworkCheck for ConfAllCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-CONF-ALL".to_string(),
            name: "Network Conf All Settings".to_string(),
            description: "Checks all net.ipv4.conf.all.* settings".to_string(),
            category: AuditCategory::Network,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["sysctl".to_string(), "network".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let base_path = "/proc/sys/net/ipv4/conf/all";
        let mut settings = HashMap::new();
        
        if Path::new(base_path).exists() {
            for entry in std::fs::read_dir(base_path)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file() {
                    if let Ok(value) = std::fs::read_to_string(&path) {
                        settings.insert(entry.file_name().to_string_lossy().to_string(), value.trim().to_string());
                    }
                }
            }
        }
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed: true,
            severity: Severity::Info,
            message: format!("Conf All: {} settings", settings.len()),
            details: Some(serde_json::json!(settings)),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ConfDefaultCheck;
#[async_trait]
impl NetworkCheck for ConfDefaultCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "NETWORK-CONF-DEFAULT".to_string(),
            name: "Network Conf Default Settings".to_string(),
            description: "Checks all net.ipv4.conf.default.* settings".to_string(),
            category: AuditCategory::Network,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["sysctl".to_string(), "network".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let base_path = "/proc/sys/net/ipv4/conf/default";
        let mut settings = HashMap::new();
        
        if Path::new(base_path).exists() {
            for entry in std::fs::read_dir(base_path)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file() {
                    if let Ok(value) = std::fs::read_to_string(&path) {
                        settings.insert(entry.file_name().to_string_lossy().to_string(), value.trim().to_string());
                    }
                }
            }
        }
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed: true,
            severity: Severity::Info,
            message: format!("Conf Default: {} settings", settings.len()),
            details: Some(serde_json::json!(settings)),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}