//! Containerfile (Dockerfile-like) parser

use std::path::Path;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Parsed containerfile
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Containerfile {
    pub base_image: String,
    pub steps: Vec<Step>,
}

/// Containerfile build step
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Step {
    From(String),
    Install(Vec<String>),
    Run(Vec<String>),
    Cmd(Vec<String>),
    Entrypoint(Vec<String>),
    Env(std::collections::HashMap<String, String>),
    Expose(Vec<String>),
    Volume(Vec<String>),
    Workdir(String),
    User(String),
    Label(std::collections::HashMap<String, String>),
    RunitService(RunitServiceDef),
}

/// Runit service definition in containerfile
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunitServiceDef {
    pub name: String,
    pub command: Vec<String>,
    pub environment: std::collections::HashMap<String, String>,
    pub depends_on: Vec<String>,
    pub user: Option<String>,
    pub working_dir: Option<String>,
    pub restart: RestartPolicy,
    pub ports: Vec<String>,
    pub volumes: Vec<String>,
}

/// Restart policy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RestartPolicy {
    Always,
    OnFailure,
    Never,
}

/// Parse Containerfile
pub async fn parse_containerfile(path: &Path) -> Result<Containerfile> {
    let content = tokio::fs::read_to_string(path).await?;
    parse_containerfile_content(&content)
}

/// Parse Containerfile content
fn parse_containerfile_content(content: &str) -> Result<Containerfile> {
    let mut steps = Vec::new();
    let mut base_image = "rustos/base:latest".to_string();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let parts: Vec<&str> = line.splitn(2, ' ').collect();
        let instruction = parts[0].to_uppercase();
        let args = parts.get(1).map(|s| s.trim()).unwrap_or("");

        match instruction.as_str() {
            "FROM" => {
                base_image = args.to_string();
                steps.push(Step::From(args.to_string()));
            }
            "INSTALL" => {
                let pkgs: Vec<String> = args.split_whitespace().map(|s| s.to_string()).collect();
                steps.push(Step::Install(pkgs));
            }
            "RUN" => {
                let cmd: Vec<String> = shell_words::split(args)?;
                steps.push(Step::Run(cmd));
            }
            "CMD" => {
                let cmd: Vec<String> = shell_words::split(args)?;
                steps.push(Step::Cmd(cmd));
            }
            "ENTRYPOINT" => {
                let cmd: Vec<String> = shell_words::split(args)?;
                steps.push(Step::Entrypoint(cmd));
            }
            "ENV" => {
                let mut env = std::collections::HashMap::new();
                for pair in args.split_whitespace() {
                    if let Some((k, v)) = pair.split_once('=') {
                        env.insert(k.to_string(), v.to_string());
                    }
                }
                steps.push(Step::Env(env));
            }
            "EXPOSE" => {
                let ports: Vec<String> = args.split_whitespace().map(|s| s.to_string()).collect();
                steps.push(Step::Expose(ports));
            }
            "VOLUME" => {
                let vols: Vec<String> = args.split_whitespace().map(|s| s.to_string()).collect();
                steps.push(Step::Volume(vols));
            }
            "WORKDIR" => {
                steps.push(Step::Workdir(args.to_string()));
            }
            "USER" => {
                steps.push(Step::User(args.to_string()));
            }
            "LABEL" => {
                let mut labels = std::collections::HashMap::new();
                for pair in args.split_whitespace() {
                    if let Some((k, v)) = pair.split_once('=') {
                        labels.insert(k.to_string(), v.trim_matches('"').to_string());
                    }
                }
                steps.push(Step::Label(labels));
            }
            "RUNIT_SERVICE" => {
                // Parse runit service definition
                // Format: RUNIT_SERVICE name="svc" command="cmd" [env="k=v"] [user="u"] [restart="always|on-failure|never"]
                let svc = parse_runit_service(args)?;
                steps.push(Step::RunitService(svc));
            }
            _ => {
                // Unknown instruction, skip or warn
                eprintln!("Warning: Unknown instruction: {}", instruction);
            }
        }
    }

    Ok(Containerfile { base_image, steps })
}

/// Parse runit service definition
fn parse_runit_service(args: &str) -> Result<RunitServiceDef> {
    let mut name = String::new();
    let mut command = Vec::new();
    let mut environment = std::collections::HashMap::new();
    let mut depends_on = Vec::new();
    let mut user = None;
    let mut working_dir = None;
    let mut restart = RestartPolicy::OnFailure;
    let mut ports = Vec::new();
    let mut volumes = Vec::new();

    // Simple key=value parsing
    for part in shell_words::split(args)? {
        if let Some((k, v)) = part.split_once('=') {
            match k {
                "name" => name = v.trim_matches('"').to_string(),
                "command" => command = shell_words::split(&v.trim_matches('"'))?,
                "env" => {
                    for pair in v.split(',') {
                        if let Some((ek, ev)) = pair.split_once('=') {
                            environment.insert(ek.to_string(), ev.to_string());
                        }
                    }
                }
                "depends" => depends_on = v.split(',').map(|s| s.to_string()).collect(),
                "user" => user = Some(v.trim_matches('"').to_string()),
                "workdir" => working_dir = Some(v.trim_matches('"').to_string()),
                "restart" => restart = match v.trim_matches('"') {
                    "always" => RestartPolicy::Always,
                    "never" => RestartPolicy::Never,
                    _ => RestartPolicy::OnFailure,
                },
                "ports" => ports = v.split(',').map(|s| s.to_string()).collect(),
                "volumes" => volumes = v.split(',').map(|s| s.to_string()).collect(),
                _ => {}
            }
        }
    }

    Ok(RunitServiceDef {
        name,
        command,
        environment,
        depends_on,
        user,
        working_dir,
        restart,
        ports,
        volumes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_containerfile() {
        let content = r#"
FROM rustos/base:latest
INSTALL nginx
RUN echo "hello"
CMD ["/usr/sbin/nginx"]
EXPOSE 80 443
ENV VAR1=value1 VAR2=value2
WORKDIR /app
USER nginx
LABEL version="1.0" maintainer="test"
"#;

        let cf = parse_containerfile_content(content).unwrap();
        assert_eq!(cf.base_image, "rustos/base:latest");
        assert_eq!(cf.steps.len(), 9);
    }

    #[test]
    fn test_parse_runit_service() {
        let args = r#"name="nginx" command="/usr/sbin/nginx" env="VAR1=val1,VAR2=val2" restart="always""#;
        let svc = parse_runit_service(args).unwrap();
        assert_eq!(svc.name, "nginx");
        assert_eq!(svc.command, vec!["/usr/sbin/nginx"]);
        assert_eq!(svc.environment.get("VAR1"), Some(&"val1".to_string()));
        assert!(matches!(svc.restart, RestartPolicy::Always));
    }
}