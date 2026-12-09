//! Cosign Configuration

use std::path::PathBuf;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Cosign configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CosignConfig {
    pub keys: KeysConfig,
    pub verification: VerificationConfig,
    pub signing: SigningConfig,
    pub verify: VerifyConfig,
    pub registry: RegistryConfig,
    pub logging: LoggingConfig,
    pub metrics: MetricsConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct KeysConfig {
    pub local: LocalKeysConfig,
    pub hsm: HsmConfig,
    pub kms: KmsConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LocalKeysConfig {
    pub path: String,
    pub auto_generate: bool,
    pub key_type: String,
    pub curve: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HsmConfig {
    pub enabled: bool,
    pub pkcs11_module: String,
    pub token_label: String,
    pub pin: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct KmsConfig {
    pub enabled: bool,
    pub provider: String,
    pub key_uri: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VerificationConfig {
    pub require_signatures: bool,
    pub trusted_signers: Vec<String>,
    pub allow_unsigned_registries: Vec<String>,
    pub policy: VerificationPolicyConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VerificationPolicyConfig {
    pub require_digest_match: bool,
    pub max_signature_age: String,
    pub require_ct_log: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SigningConfig {
    pub identity: String,
    pub oidc_provider: String,
    pub cert_chain: String,
    pub attestation: AttestationConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AttestationConfig {
    pub slsa_provenance: bool,
    pub sbom: bool,
    pub custom: Vec<CustomAttestationConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CustomAttestationConfig {
    pub r#type: String,
    pub predicate_type: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VerifyConfig {
    pub check_ct_log: bool,
    pub offline: bool,
    pub max_signatures: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegistryConfig {
    pub default: String,
    pub registries: std::collections::HashMap<String, RegistryEntryConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegistryEntryConfig {
    pub insecure: bool,
    pub auth_file: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoggingConfig {
    pub level: String,
    pub format: String,
    pub output: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MetricsConfig {
    pub enabled: bool,
    pub port: u16,
    pub path: String,
}

impl Default for CosignConfig {
    fn default() -> Self {
        let mut registries = std::collections::HashMap::new();
        registries.insert("registry.rustos.local".to_string(), RegistryEntryConfig {
            insecure: true,
            auth_file: "/etc/containers/auth.json".to_string(),
        });
        registries.insert("docker.io".to_string(), RegistryEntryConfig {
            insecure: false,
            auth_file: "/home/user/.docker/config.json".to_string(),
        });
        registries.insert("ghcr.io".to_string(), RegistryEntryConfig {
            insecure: false,
            auth_file: "/home/user/.docker/config.json".to_string(),
        });

        Self {
            keys: KeysConfig {
                local: LocalKeysConfig {
                    path: "/etc/cosign/keys".to_string(),
                    auto_generate: true,
                    key_type: "ecdsa".to_string(),
                    curve: "P-256".to_string(),
                },
                hsm: HsmConfig {
                    enabled: false,
                    pkcs11_module: "".to_string(),
                    token_label: "".to_string(),
                    pin: "".to_string(),
                },
                kms: KmsConfig {
                    enabled: false,
                    provider: "".to_string(),
                    key_uri: "".to_string(),
                },
            },
            verification: VerificationConfig {
                require_signatures: true,
                trusted_signers: vec![
                    "rustos-release@rustos.local".to_string(),
                    "rustos-ci@rustos.local".to_string(),
                ],
                allow_unsigned_registries: vec![
                    "localhost:5000".to_string(),
                    "registry.rustos.local".to_string(),
                ],
                policy: VerificationPolicyConfig {
                    require_digest_match: true,
                    max_signature_age: "8760h".to_string(),
                    require_ct_log: false,
                },
            },
            signing: SigningConfig {
                identity: "rustos-release@rustos.local".to_string(),
                oidc_provider: "https://accounts.google.com".to_string(),
                cert_chain: "/etc/cosign/certs/chain.pem".to_string(),
                attestation: AttestationConfig {
                    slsa_provenance: true,
                    sbom: true,
                    custom: vec![
                        CustomAttestationConfig {
                            r#type: "https://rustos.local/attestation/build-info".to_string(),
                            predicate_type: "https://slsa.dev/provenance/v1".to_string(),
                        }
                    ],
                },
            },
            verify: VerifyConfig {
                check_ct_log: false,
                offline: false,
                max_signatures: 10,
            },
            registry: RegistryConfig {
                default: "registry.rustos.local".to_string(),
                registries,
            },
            logging: LoggingConfig {
                level: "info".to_string(),
                format: "json".to_string(),
                output: "/var/log/rustos-cosign.log".to_string(),
            },
            metrics: MetricsConfig {
                enabled: true,
                port: 9091,
                path: "/metrics".to_string(),
            },
        }
    }
}

/// Load Cosign configuration from file
pub fn load_config(path: &PathBuf) -> Result<CosignConfig> {
    let content = std::fs::read_to_string(path)?;
    let config: CosignConfig = serde_yaml::from_str(&content)?;
    Ok(config)
}

/// Save Cosign configuration to file
pub fn save_config(config: &CosignConfig, path: &PathBuf) -> Result<()> {
    let content = serde_yaml::to_string(config)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Generate default Cosign configuration
pub fn generate_default_config() -> String {
    let config = CosignConfig::default();
    serde_yaml::to_string(&config).unwrap()
}