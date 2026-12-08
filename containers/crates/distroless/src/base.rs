//! Base distroless image specification

use crate::oci_builder::{ImageSpec, ConfigSpec, LayerSpec, RunitServiceSpec, RestartPolicy};
use std::collections::HashMap;

/// Create base distroless image spec (musl + busybox + runit)
pub fn create_base_spec(name: &str, version: &str) -> ImageSpec {
    ImageSpec {
        name: name.to_string(),
        version: version.to_string(),
        base: None,
        packages: vec![
            "musl".to_string(),
            "busybox".to_string(),
            "runit".to_string(),
            "ca-certificates".to_string(),
            "tzdata".to_string(),
        ],
        runit_services: Some(vec![
            RunitServiceSpec {
                name: "runit-init".to_string(),
                command: vec!["/sbin/runit-init".to_string()],
                environment: HashMap::new(),
                depends_on: vec![],
                user: None,
                working_dir: Some("/".to_string()),
                restart: RestartPolicy::Always,
            },
        ]),
        layers: vec![
            LayerSpec {
                name: "base-system".to_string(),
                paths: vec![
                    "/bin".to_string(),
                    "/sbin".to_string(),
                    "/lib".to_string(),
                    "/usr/bin".to_string(),
                    "/usr/sbin".to_string(),
                    "/usr/lib".to_string(),
                    "/etc".to_string(),
                    "/var".to_string(),
                ],
                exclude: vec![
                    "/var/cache".to_string(),
                    "/var/tmp".to_string(),
                    "/tmp".to_string(),
                ],
            },
        ],
        config: ConfigSpec {
            entrypoint: Some(vec!["/sbin/runit-init".to_string()]),
            cmd: None,
            env: {
                let mut env = HashMap::new();
                env.insert("PATH".to_string(), "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string());
                env.insert("TERM".to_string(), "xterm".to_string());
                env.insert("CONTAINER".to_string(), "rustos".to_string());
                env
            },
            working_dir: Some("/".to_string()),
            user: None,
            exposed_ports: vec![],
            volumes: vec![],
            labels: {
                let mut labels = HashMap::new();
                labels.insert("org.opencontainers.image.title".to_string(), "RUSTOS Base".to_string());
                labels.insert("org.opencontainers.image.description".to_string(), "Minimal RUSTOS base image with musl, busybox, and runit".to_string());
                labels.insert("org.rust.variant".to_string(), "base".to_string());
                labels
            },
        },
        annotations: HashMap::new(),
    }
}

/// Create minimal base spec (just musl + runit)
pub fn create_minimal_base_spec(name: &str, version: &str) -> ImageSpec {
    let mut spec = create_base_spec(name, version);
    spec.packages = vec![
        "musl".to_string(),
        "runit".to_string(),
        "ca-certificates".to_string(),
    ];
    spec.config.labels.insert("org.rust.variant".to_string(), "minimal".to_string());
    spec
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base_spec() {
        let spec = create_base_spec("test/base", "1.0");
        assert_eq!(spec.name, "test/base");
        assert!(spec.packages.contains(&"musl".to_string()));
        assert!(spec.packages.contains(&"busybox".to_string()));
        assert!(spec.packages.contains(&"runit".to_string()));
        assert_eq!(spec.config.entrypoint, Some(vec!["/sbin/runit-init".to_string()]));
    }
}