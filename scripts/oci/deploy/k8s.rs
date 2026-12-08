#!/usr/bin/env rust
//! Kubernetes Deployment Templates Generator
//! Creates production-ready K8s manifests from image metadata

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct K8sDeployOptions {
    pub image: String,
    pub name: String,
    pub namespace: String,
    pub replicas: u32,
    pub labels: HashMap<String, String>,
    pub annotations: HashMap<String, String>,
    pub resources: ResourceRequirements,
    pub env: Vec<EnvVar>,
    pub env_from: Vec<EnvFromSource>,
    pub ports: Vec<ContainerPort>,
    pub liveness_probe: Option<Probe>,
    pub readiness_probe: Option<Probe>,
    pub startup_probe: Option<Probe>,
    pub volumes: Vec<Volume>,
    pub volume_mounts: Vec<VolumeMount>,
    pub security_context: PodSecurityContext,
    pub container_security_context: ContainerSecurityContext,
    pub service_account: Option<String>,
    pub node_selector: HashMap<String, String>,
    pub tolerations: Vec<Toleration>,
    pub affinity: Option<Affinity>,
    pub service: Option<ServiceConfig>,
    pub ingress: Option<IngressConfig>,
    pub hpa: Option<HpaConfig>,
    pub pdb: Option<PdbConfig>,
    pub network_policy: Option<NetworkPolicyConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceRequirements {
    pub limits: HashMap<String, String>,
    pub requests: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvVar {
    pub name: String,
    pub value: Option<String>,
    pub value_from: Option<EnvVarSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvVarSource {
    pub field_ref: Option<ObjectFieldSelector>,
    pub config_map_key_ref: Option<ConfigMapKeySelector>,
    pub secret_key_ref: Option<SecretKeySelector>,
    pub resource_field_ref: Option<ResourceFieldSelector>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectFieldSelector {
    pub api_version: String,
    pub field_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigMapKeySelector {
    pub name: String,
    pub key: String,
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretKeySelector {
    pub name: String,
    pub key: String,
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceFieldSelector {
    pub container_name: String,
    pub resource: String,
    pub divisor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvFromSource {
    pub prefix: Option<String>,
    pub config_map_ref: Option<ConfigMapEnvSource>,
    pub secret_ref: Option<SecretEnvSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigMapEnvSource {
    pub name: String,
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretEnvSource {
    pub name: String,
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerPort {
    pub name: Option<String>,
    pub container_port: i32,
    pub protocol: String,
    pub host_port: Option<i32>,
    pub host_ip: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Probe {
    pub http_get: Option<HttpGetAction>,
    pub tcp_socket: Option<TcpSocketAction>,
    pub exec: Option<ExecAction>,
    pub grpc: Option<GrpcAction>,
    pub initial_delay_seconds: i32,
    pub period_seconds: i32,
    pub timeout_seconds: i32,
    pub success_threshold: i32,
    pub failure_threshold: i32,
    pub termination_grace_period_seconds: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpGetAction {
    pub path: String,
    pub port: IntOrString,
    pub host: Option<String>,
    pub scheme: String,
    pub http_headers: Vec<HttpHeader>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum IntOrString {
    Int(i32),
    String(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TcpSocketAction {
    pub port: IntOrString,
    pub host: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecAction {
    pub command: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrpcAction {
    pub port: i32,
    pub service: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Volume {
    pub name: String,
    pub volume_source: VolumeSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VolumeSource {
    EmptyDir(EmptyDirVolumeSource),
    HostPath(HostPathVolumeSource),
    PersistentVolumeClaim(PersistentVolumeClaimVolumeSource),
    ConfigMap(ConfigMapVolumeSource),
    Secret(SecretVolumeSource),
    DownwardAPI(DownwardAPIVolumeSource),
    Projected(ProjectedVolumeSource),
    Ephemeral(EphemeralVolumeSource),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmptyDirVolumeSource {
    pub medium: String,
    pub size_limit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostPathVolumeSource {
    pub path: String,
    pub type_: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistentVolumeClaimVolumeSource {
    pub claim_name: String,
    pub read_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigMapVolumeSource {
    pub name: String,
    pub items: Vec<KeyToPath>,
    pub optional: bool,
    pub default_mode: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretVolumeSource {
    pub secret_name: String,
    pub items: Vec<KeyToPath>,
    pub optional: bool,
    pub default_mode: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyToPath {
    pub key: String,
    pub path: String,
    pub mode: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownwardAPIVolumeSource {
    pub items: Vec<DownwardAPIVolumeFile>,
    pub default_mode: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownwardAPIVolumeFile {
    pub path: String,
    pub field_ref: Option<ObjectFieldSelector>,
    pub resource_field_ref: Option<ResourceFieldSelector>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectedVolumeSource {
    pub sources: Vec<VolumeProjection>,
    pub default_mode: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VolumeProjection {
    Secret(SecretProjection),
    ConfigMap(ConfigMapProjection),
    DownwardAPI(DownwardAPIProjection),
    ServiceAccountToken(ServiceAccountTokenProjection),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretProjection {
    pub local_object_reference: LocalObjectReference,
    pub items: Vec<KeyToPath>,
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigMapProjection {
    pub local_object_reference: LocalObjectReference,
    pub items: Vec<KeyToPath>,
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownwardAPIProjection {
    pub items: Vec<DownwardAPIVolumeFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceAccountTokenProjection {
    pub audience: String,
    pub expiration_seconds: i64,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalObjectReference {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EphemeralVolumeSource {
    pub volume_claim_template: PersistentVolumeClaimTemplate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistentVolumeClaimTemplate {
    pub metadata: ObjectMeta,
    pub spec: PersistentVolumeClaimSpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectMeta {
    pub name: String,
    pub namespace: Option<String>,
    pub labels: HashMap<String, String>,
    pub annotations: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistentVolumeClaimSpec {
    pub access_modes: Vec<String>,
    pub resources: ResourceRequirements,
    pub storage_class_name: Option<String>,
    pub volume_name: Option<String>,
    pub volume_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeMount {
    pub name: String,
    pub mount_path: String,
    pub sub_path: Option<String>,
    pub read_only: bool,
    pub sub_path_expr: Option<String>,
    pub mount_propagation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodSecurityContext {
    pub fs_group: Option<i64>,
    pub fs_group_change_policy: Option<String>,
    pub run_as_group: Option<i64>,
    pub run_as_non_root: bool,
    pub run_as_user: Option<i64>,
    pub se_linux_options: Option<SELinuxOptions>,
    pub supplemental_groups: Vec<i64>,
    pub sysctls: Vec<Sysctl>,
    pub windows_options: Option<WindowsSecurityContextOptions>,
    pub app_armor_profile: Option<AppArmorProfile>,
    pub seccomp_profile: Option<SeccompProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerSecurityContext {
    pub allow_privilege_escalation: Option<bool>,
    pub capabilities: Option<Capabilities>,
    pub privileged: Option<bool>,
    pub proc_mount: Option<String>,
    pub read_only_root_filesystem: Option<bool>,
    pub run_as_group: Option<i64>,
    pub run_as_non_root: Option<bool>,
    pub run_as_user: Option<i64>,
    pub se_linux_options: Option<SELinuxOptions>,
    pub windows_options: Option<WindowsSecurityContextOptions>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    pub add: Vec<String>,
    pub drop: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SELinuxOptions {
    pub level: String,
    pub role: String,
    pub type_: String,
    pub user: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowsSecurityContextOptions {
    pub gmsa_credential_spec: String,
    pub gmsa_credential_spec_name: String,
    pub run_as_user_name: String,
    pub host_process: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sysctl {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppArmorProfile {
    pub type_: String,
    pub localhost_profile: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeccompProfile {
    pub type_: String,
    pub localhost_profile: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Toleration {
    pub key: Option<String>,
    pub operator: String,
    pub value: Option<String>,
    pub effect: Option<String>,
    pub toleration_seconds: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Affinity {
    pub node_affinity: Option<NodeAffinity>,
    pub pod_affinity: Option<PodAffinity>,
    pub pod_anti_affinity: Option<PodAntiAffinity>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeAffinity {
    pub required_during_scheduling_ignored_during_execution: Option<NodeSelector>,
    pub preferred_during_scheduling_ignored_during_execution: Vec<PreferredSchedulingTerm>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeSelector {
    pub node_selector_terms: Vec<NodeSelectorTerm>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeSelectorTerm {
    pub match_expressions: Vec<NodeSelectorRequirement>,
    pub match_fields: Vec<NodeSelectorRequirement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeSelectorRequirement {
    pub key: String,
    pub operator: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreferredSchedulingTerm {
    pub weight: i32,
    pub preference: NodeSelectorTerm,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodAffinity {
    pub required_during_scheduling_ignored_during_execution: Vec<PodAffinityTerm>,
    pub preferred_during_scheduling_ignored_during_execution: Vec<WeightedPodAffinityTerm>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodAffinityTerm {
    pub label_selector: Option<LabelSelector>,
    pub namespaces: Vec<String>,
    pub topology_key: String,
    pub match_label_keys: Vec<String>,
    pub mismatch_label_keys: Vec<String>,
    pub namespace_selector: Option<LabelSelector>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeightedPodAffinityTerm {
    pub weight: i32,
    pub pod_affinity_term: PodAffinityTerm,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodAntiAffinity {
    pub required_during_scheduling_ignored_during_execution: Vec<PodAffinityTerm>,
    pub preferred_during_scheduling_ignored_during_execution: Vec<WeightedPodAffinityTerm>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelSelector {
    pub match_expressions: Vec<LabelSelectorRequirement>,
    pub match_labels: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelSelectorRequirement {
    pub key: String,
    pub operator: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub name: String,
    pub type_: String,
    pub ports: Vec<ServicePort>,
    pub selector: HashMap<String, String>,
    pub annotations: HashMap<String, String>,
    pub external_ips: Vec<String>,
    pub load_balancer_ip: Option<String>,
    pub load_balancer_source_ranges: Vec<String>,
    pub external_traffic_policy: String,
    pub internal_traffic_policy: String,
    pub ip_families: Vec<String>,
    pub ip_family_policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServicePort {
    pub name: Option<String>,
    pub protocol: String,
    pub port: i32,
    pub target_port: IntOrString,
    pub node_port: Option<i32>,
    pub app_protocol: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngressConfig {
    pub name: String,
    pub class_name: Option<String>,
    pub annotations: HashMap<String, String>,
    pub tls: Vec<IngressTls>,
    pub rules: Vec<IngressRule>,
    pub default_backend: Option<IngressBackend>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngressTls {
    pub hosts: Vec<String>,
    pub secret_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngressRule {
    pub host: String,
    pub http: HTTPIngressRuleValue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HTTPIngressRuleValue {
    pub paths: Vec<HTTPIngressPath>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HTTPIngressPath {
    pub path: String,
    pub path_type: String,
    pub backend: IngressBackend,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngressBackend {
    pub service: Option<IngressServiceBackend>,
    pub resource: Option<core::k8s::ResourceBackend>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngressServiceBackend {
    pub name: String,
    pub port: IntOrString,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HpaConfig {
    pub name: String,
    pub min_replicas: i32,
    pub max_replicas: i32,
    pub target_cpu_utilization: Option<i32>,
    pub target_memory_utilization: Option<i32>,
    pub metrics: Vec<MetricSpec>,
    pub behavior: Option<HpaBehavior>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricSpec {
    pub type_: String,
    pub resource: Option<ResourceMetricSource>,
    pub pods: Option<PodsMetricSource>,
    pub object: Option<ObjectMetricSource>,
    pub external: Option<ExternalMetricSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceMetricSource {
    pub name: String,
    pub target: MetricTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodsMetricSource {
    pub metric: MetricIdentifier,
    pub target: MetricTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectMetricSource {
    pub described_object: CrossVersionObjectReference,
    pub metric: MetricIdentifier,
    pub target: MetricTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalMetricSource {
    pub metric: MetricIdentifier,
    pub target: MetricTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricIdentifier {
    pub name: String,
    pub selector: Option<LabelSelector>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricTarget {
    pub type_: String,
    pub value: Option<String>,
    pub average_value: Option<String>,
    pub average_utilization: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossVersionObjectReference {
    pub api_version: String,
    pub kind: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HpaBehavior {
    pub scale_down: Option<HpaScalingRules>,
    pub scale_up: Option<HpaScalingRules>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HpaScalingRules {
    pub stabilization_window_seconds: Option<i32>,
    pub policies: Vec<HpaScalingPolicy>,
    pub select_policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HpaScalingPolicy {
    pub type_: String,
    pub value: i32,
    pub period_seconds: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdbConfig {
    pub name: String,
    pub min_available: Option<IntOrString>,
    pub max_unavailable: Option<IntOrString>,
    pub selector: LabelSelector,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPolicyConfig {
    pub name: String,
    pub pod_selector: LabelSelector,
    pub policy_types: Vec<String>,
    pub ingress: Vec<NetworkPolicyIngressRule>,
    pub egress: Vec<NetworkPolicyEgressRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPolicyIngressRule {
    pub ports: Vec<NetworkPolicyPort>,
    pub from: Vec<NetworkPolicyPeer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPolicyEgressRule {
    pub ports: Vec<NetworkPolicyPort>,
    pub to: Vec<NetworkPolicyPeer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPolicyPort {
    pub protocol: Option<String>,
    pub port: Option<IntOrString>,
    pub end_port: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPolicyPeer {
    pub pod_selector: Option<LabelSelector>,
    pub namespace_selector: Option<LabelSelector>,
    pub ip_block: Option<IPBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IPBlock {
    pub cidr: String,
    pub except: Vec<String>,
}

pub struct K8sTemplateGenerator {
    output_dir: PathBuf,
}

impl K8sTemplateGenerator {
    pub fn new(output_dir: PathBuf) -> Self {
        Self { output_dir }
    }

    pub fn generate_all(&self, options: K8sDeployOptions) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        
        files.push(self.generate_deployment(&options)?);
        files.push(self.generate_service(&options)?);
        
        if options.ingress.is_some() {
            files.push(self.generate_ingress(&options)?);
        }
        
        if options.hpa.is_some() {
            files.push(self.generate_hpa(&options)?);
        }
        
        if options.pdb.is_some() {
            files.push(self.generate_pdb(&options)?);
        }
        
        if options.network_policy.is_some() {
            files.push(self.generate_network_policy(&options)?);
        }
        
        files.push(self.generate_kustomization(&options)?);
        
        Ok(files)
    }

    fn generate_deployment(&self, options: &K8sDeployOptions) -> Result<PathBuf> {
        let deployment = Deployment {
            api_version: "apps/v1".to_string(),
            kind: "Deployment".to_string(),
            metadata: ObjectMeta {
                name: options.name.clone(),
                namespace: Some(options.namespace.clone()),
                labels: options.labels.clone(),
                annotations: options.annotations.clone(),
            },
            spec: DeploymentSpec {
                replicas: Some(options.replicas),
                selector: LabelSelector {
                    match_labels: options.labels.clone(),
                    match_expressions: vec![],
                },
                template: PodTemplateSpec {
                    metadata: ObjectMeta {
                        name: "".to_string(),
                        namespace: None,
                        labels: options.labels.clone(),
                        annotations: options.annotations.clone(),
                    },
                    spec: PodSpec {
                        service_account_name: options.service_account.clone(),
                        security_context: Some(options.security_context.clone()),
                        containers: vec![Container {
                            name: options.name.clone(),
                            image: options.image.clone(),
                            image_pull_policy: "IfNotPresent".to_string(),
                            command: vec![],
                            args: vec![],
                            working_dir: "".to_string(),
                            ports: options.ports.clone(),
                            env: options.env.clone(),
                            env_from: options.env_from.clone(),
                            resources: Some(options.resources.clone()),
                            volume_mounts: options.volume_mounts.clone(),
                            liveness_probe: options.liveness_probe.clone(),
                            readiness_probe: options.readiness_probe.clone(),
                            startup_probe: options.startup_probe.clone(),
                            lifecycle: None,
                            termination_message_path: "/dev/termination-log".to_string(),
                            termination_message_policy: "File".to_string(),
                            security_context: Some(options.container_security_context.clone()),
                            stdin: false,
                            stdin_once: false,
                            tty: false,
                        }],
                        volumes: options.volumes.clone(),
                        node_selector: if options.node_selector.is_empty() { None } else { Some(options.node_selector.clone()) },
                        tolerations: if options.tolerations.is_empty() { None } else { Some(options.tolerations.clone()) },
                        affinity: options.affinity.clone(),
                        priority_class_name: "".to_string(),
                        dns_policy: "ClusterFirst".to_string(),
                        dns_config: None,
                        restart_policy: "Always".to_string(),
                        scheduler_name: "default-scheduler".to_string(),
                        runtime_class_name: None,
                        enable_service_links: true,
                        host_network: false,
                        host_pid: false,
                        host_ipc: false,
                        share_process_namespace: None,
                        security_context: Some(options.security_context.clone()),
                        image_pull_secrets: vec![],
                        host_aliases: vec![],
                        init_containers: vec![],
                        ephemeral_containers: vec![],
                    },
                },
                strategy: DeploymentStrategy {
                    type_: "RollingUpdate".to_string(),
                    rolling_update: Some(RollingUpdateDeployment {
                        max_unavailable: Some(IntOrString::String("25%".to_string())),
                        max_surge: Some(IntOrString::String("25%".to_string())),
                    }),
                },
                min_ready_seconds: 0,
                revision_history_limit: Some(10),
                paused: false,
                progress_deadline_seconds: Some(600),
            },
        };

        let path = self.output_dir.join(format!("{}-deployment.yaml", options.name));
        let content = serde_yaml::to_string(&deployment)?;
        std::fs::write(&path, content)?;
        Ok(path)
    }

    fn generate_service(&self, options: &K8sDeployOptions) -> Result<PathBuf> {
        if let Some(svc) = &options.service {
            let service = Service {
                api_version: "v1".to_string(),
                kind: "Service".to_string(),
                metadata: ObjectMeta {
                    name: svc.name.clone(),
                    namespace: Some(options.namespace.clone()),
                    labels: options.labels.clone(),
                    annotations: svc.annotations.clone(),
                },
                spec: ServiceSpec {
                    type_: Some(svc.type_.clone()),
                    ports: svc.ports.clone(),
                    selector: if svc.selector.is_empty() { None } else { Some(svc.selector.clone()) },
                    cluster_ip: None,
                    cluster_ips: None,
                    external_ips: if svc.external_ips.is_empty() { None } else { Some(svc.external_ips.clone()) },
                    load_balancer_ip: svc.load_balancer_ip.clone(),
                    load_balancer_source_ranges: if svc.load_balancer_source_ranges.is_empty() { None } else { Some(svc.load_balancer_source_ranges.clone()) },
                    external_traffic_policy: Some(svc.external_traffic_policy.clone()),
                    internal_traffic_policy: Some(svc.internal_traffic_policy.clone()),
                    ip_families: if svc.ip_families.is_empty() { None } else { Some(svc.ip_families.clone()) },
                    ip_family_policy: Some(svc.ip_family_policy.clone()),
                    allocate_load_balancer_node_ports: None,
                    load_balancer_class: None,
                    session_affinity: Some("None".to_string()),
                    session_affinity_config: None,
                    publish_not_ready_addresses: None,
                },
            };

            let path = self.output_dir.join(format!("{}-service.yaml", options.name));
            let content = serde_yaml::to_string(&service)?;
            std::fs::write(&path, content)?;
            Ok(path)
        } else {
            let default_svc = ServiceConfig {
                name: format!("{}-svc", options.name),
                type_: "ClusterIP".to_string(),
                ports: vec![ServicePort {
                    name: Some("http".to_string()),
                    protocol: "TCP".to_string(),
                    port: 80,
                    target_port: IntOrString::Int(8080),
                    node_port: None,
                    app_protocol: Some("http".to_string()),
                }],
                selector: options.labels.clone(),
                annotations: HashMap::new(),
                external_ips: vec![],
                load_balancer_ip: None,
                load_balancer_source_ranges: vec![],
                external_traffic_policy: "Cluster".to_string(),
                internal_traffic_policy: "Cluster".to_string(),
                ip_families: vec!["IPv4".to_string()],
                ip_family_policy: "SingleStack".to_string(),
            };
            
            let mut opts = options.clone();
            opts.service = Some(default_svc);
            self.generate_service(&opts)
        }
    }

    fn generate_ingress(&self, options: &K8sDeployOptions) -> Result<PathBuf> {
        if let Some(ing) = &options.ingress {
            let ingress = Ingress {
                api_version: "networking.k8s.io/v1".to_string(),
                kind: "Ingress".to_string(),
                metadata: ObjectMeta {
                    name: ing.name.clone(),
                    namespace: Some(options.namespace.clone()),
                    labels: options.labels.clone(),
                    annotations: ing.annotations.clone(),
                },
                spec: IngressSpec {
                    ingress_class_name: ing.class_name.clone(),
                    default_backend: ing.default_backend.clone(),
                    tls: ing.tls.clone(),
                    rules: ing.rules.clone(),
                },
            };

            let path = self.output_dir.join(format!("{}-ingress.yaml", options.name));
            let content = serde_yaml::to_string(&ingress)?;
            std::fs::write(&path, content)?;
            Ok(path)
        } else {
            anyhow::bail!("No ingress config provided")
        }
    }

    fn generate_hpa(&self, options: &K8sDeployOptions) -> Result<PathBuf> {
        if let Some(hpa) = &options.hpa {
            let hpa_obj = HorizontalPodAutoscaler {
                api_version: "autoscaling/v2".to_string(),
                kind: "HorizontalPodAutoscaler".to_string(),
                metadata: ObjectMeta {
                    name: hpa.name.clone(),
                    namespace: Some(options.namespace.clone()),
                    labels: options.labels.clone(),
                    annotations: HashMap::new(),
                },
                spec: HorizontalPodAutoscalerSpec {
                    scale_target_ref: CrossVersionObjectReference {
                        api_version: "apps/v1".to_string(),
                        kind: "Deployment".to_string(),
                        name: options.name.clone(),
                    },
                    min_replicas: hpa.min_replicas,
                    max_replicas: hpa.max_replicas,
                    metrics: if hpa.metrics.is_empty() {
                        vec![MetricSpec {
                            type_: "Resource".to_string(),
                            resource: Some(ResourceMetricSource {
                                name: "cpu".to_string(),
                                target: MetricTarget {
                                    type_: "Utilization".to_string(),
                                    value: None,
                                    average_value: None,
                                    average_utilization: hpa.target_cpu_utilization,
                                },
                            }),
                            pods: None,
                            object: None,
                            external: None,
                        }]
                    } else {
                        hpa.metrics.clone()
                    },
                    behavior: hpa.behavior.clone(),
                },
            };

            let path = self.output_dir.join(format!("{}-hpa.yaml", options.name));
            let content = serde_yaml::to_string(&hpa_obj)?;
            std::fs::write(&path, content)?;
            Ok(path)
        } else {
            anyhow::bail!("No HPA config provided")
        }
    }

    fn generate_pdb(&self, options: &K8sDeployOptions) -> Result<PathBuf> {
        if let Some(pdb) = &options.pdb {
            let pdb_obj = PodDisruptionBudget {
                api_version: "policy/v1".to_string(),
                kind: "PodDisruptionBudget".to_string(),
                metadata: ObjectMeta {
                    name: pdb.name.clone(),
                    namespace: Some(options.namespace.clone()),
                    labels: options.labels.clone(),
                    annotations: HashMap::new(),
                },
                spec: PodDisruptionBudgetSpec {
                    min_available: pdb.min_available.clone(),
                    max_unavailable: pdb.max_unavailable.clone(),
                    selector: Some(pdb.selector.clone()),
                },
            };

            let path = self.output_dir.join(format!("{}-pdb.yaml", options.name));
            let content = serde_yaml::to_string(&pdb_obj)?;
            std::fs::write(&path, content)?;
            Ok(path)
        } else {
            anyhow::bail!("No PDB config provided")
        }
    }

    fn generate_network_policy(&self, options: &K8sDeployOptions) -> Result<PathBuf> {
        if let Some(np) = &options.network_policy {
            let netpol = NetworkPolicy {
                api_version: "networking.k8s.io/v1".to_string(),
                kind: "NetworkPolicy".to_string(),
                metadata: ObjectMeta {
                    name: np.name.clone(),
                    namespace: Some(options.namespace.clone()),
                    labels: options.labels.clone(),
                    annotations: HashMap::new(),
                },
                spec: NetworkPolicySpec {
                    pod_selector: np.pod_selector.clone(),
                    policy_types: np.policy_types.clone(),
                    ingress: np.ingress.clone(),
                    egress: np.egress.clone(),
                },
            };

            let path = self.output_dir.join(format!("{}-networkpolicy.yaml", options.name));
            let content = serde_yaml::to_string(&netpol)?;
            std::fs::write(&path, content)?;
            Ok(path)
        } else {
            anyhow::bail!("No NetworkPolicy config provided")
        }
    }

    fn generate_kustomization(&self, options: &K8sDeployOptions) -> Result<PathBuf> {
        let kustomization = Kustomization {
            api_version: "kustomize.config.k8s.io/v1beta1".to_string(),
            kind: "Kustomization".to_string(),
            namespace: options.namespace.clone(),
            resources: vec![
                format!("{}-deployment.yaml", options.name),
                format!("{}-service.yaml", options.name),
            ],
            common_labels: options.labels.clone(),
            common_annotations: options.annotations.clone(),
            images: vec![ImageTag {
                name: options.image.split(':').next().unwrap_or(&options.image).to_string(),
                new_tag: options.image.split(':').nth(1).unwrap_or("latest").to_string(),
                new_name: None,
                digest: None,
            }],
            config_map_generator: vec![],
            secret_generator: vec![],
        };

        if options.ingress.is_some() {
            kustomization.resources.push(format!("{}-ingress.yaml", options.name));
        }
        if options.hpa.is_some() {
            kustomization.resources.push(format!("{}-hpa.yaml", options.name));
        }
        if options.pdb.is_some() {
            kustomization.resources.push(format!("{}-pdb.yaml", options.name));
        }
        if options.network_policy.is_some() {
            kustomization.resources.push(format!("{}-networkpolicy.yaml", options.name));
        }

        let path = self.output_dir.join("kustomization.yaml");
        let content = serde_yaml::to_string(&kustomization)?;
        std::fs::write(&path, content)?;
        Ok(path)
    }
}

#[derive(Debug, Serialize)]
struct Deployment {
    api_version: String,
    kind: String,
    metadata: ObjectMeta,
    spec: DeploymentSpec,
}

#[derive(Debug, Serialize)]
struct DeploymentSpec {
    replicas: Option<u32>,
    selector: LabelSelector,
    template: PodTemplateSpec,
    strategy: DeploymentStrategy,
    min_ready_seconds: i32,
    revision_history_limit: Option<i32>,
    paused: bool,
    progress_deadline_seconds: Option<i32>,
}

#[derive(Debug, Serialize)]
struct DeploymentStrategy {
    type_: String,
    rolling_update: Option<RollingUpdateDeployment>,
}

#[derive(Debug, Serialize)]
struct RollingUpdateDeployment {
    max_unavailable: Option<IntOrString>,
    max_surge: Option<IntOrString>,
}

#[derive(Debug, Serialize)]
struct PodTemplateSpec {
    metadata: ObjectMeta,
    spec: PodSpec,
}

#[derive(Debug, Serialize)]
struct PodSpec {
    service_account_name: Option<String>,
    security_context: Option<PodSecurityContext>,
    containers: Vec<Container>,
    volumes: Vec<Volume>,
    node_selector: Option<HashMap<String, String>>,
    tolerations: Option<Vec<Toleration>>,
    affinity: Option<Affinity>,
    priority_class_name: String,
    dns_policy: String,
    dns_config: Option<serde_json::Value>,
    restart_policy: String,
    scheduler_name: String,
    runtime_class_name: Option<String>,
    enable_service_links: bool,
    host_network: bool,
    host_pid: bool,
    host_ipc: bool,
    share_process_namespace: Option<bool>,
    security_context: Option<PodSecurityContext>,
    image_pull_secrets: Vec<LocalObjectReference>,
    host_aliases: Vec<serde_json::Value>,
    init_containers: Vec<Container>,
    ephemeral_containers: Vec<Container>,
}

#[derive(Debug, Serialize)]
struct Container {
    name: String,
    image: String,
    image_pull_policy: String,
    command: Vec<String>,
    args: Vec<String>,
    working_dir: String,
    ports: Vec<ContainerPort>,
    env: Vec<EnvVar>,
    env_from: Vec<EnvFromSource>,
    resources: Option<ResourceRequirements>,
    volume_mounts: Vec<VolumeMount>,
    liveness_probe: Option<Probe>,
    readiness_probe: Option<Probe>,
    startup_probe: Option<Probe>,
    lifecycle: Option<serde_json::Value>,
    termination_message_path: String,
    termination_message_policy: String,
    security_context: Option<ContainerSecurityContext>,
    stdin: bool,
    stdin_once: bool,
    tty: bool,
}

#[derive(Debug, Serialize)]
struct Service {
    api_version: String,
    kind: String,
    metadata: ObjectMeta,
    spec: ServiceSpec,
}

#[derive(Debug, Serialize)]
struct ServiceSpec {
    type_: Option<String>,
    ports: Vec<ServicePort>,
    selector: Option<HashMap<String, String>>,
    cluster_ip: Option<String>,
    cluster_ips: Option<Vec<String>>,
    external_ips: Option<Vec<String>>,
    load_balancer_ip: Option<String>,
    load_balancer_source_ranges: Option<Vec<String>>,
    external_traffic_policy: Option<String>,
    internal_traffic_policy: Option<String>,
    ip_families: Option<Vec<String>>,
    ip_family_policy: Option<String>,
    allocate_load_balancer_node_ports: Option<bool>,
    load_balancer_class: Option<String>,
    session_affinity: Option<String>,
    session_affinity_config: Option<serde_json::Value>,
    publish_not_ready_addresses: Option<bool>,
}

#[derive(Debug, Serialize)]
struct Ingress {
    api_version: String,
    kind: String,
    metadata: ObjectMeta,
    spec: IngressSpec,
}

#[derive(Debug, Serialize)]
struct IngressSpec {
    ingress_class_name: Option<String>,
    default_backend: Option<IngressBackend>,
    tls: Vec<IngressTls>,
    rules: Vec<IngressRule>,
}

#[derive(Debug, Serialize)]
struct HorizontalPodAutoscaler {
    api_version: String,
    kind: String,
    metadata: ObjectMeta,
    spec: HorizontalPodAutoscalerSpec,
}

#[derive(Debug, Serialize)]
struct HorizontalPodAutoscalerSpec {
    scale_target_ref: CrossVersionObjectReference,
    min_replicas: i32,
    max_replicas: i32,
    metrics: Vec<MetricSpec>,
    behavior: Option<HpaBehavior>,
}

#[derive(Debug, Serialize)]
struct PodDisruptionBudget {
    api_version: String,
    kind: String,
    metadata: ObjectMeta,
    spec: PodDisruptionBudgetSpec,
}

#[derive(Debug, Serialize)]
struct PodDisruptionBudgetSpec {
    min_available: Option<IntOrString>,
    max_unavailable: Option<IntOrString>,
    selector: Option<LabelSelector>,
}

#[derive(Debug, Serialize)]
struct NetworkPolicy {
    api_version: String,
    kind: String,
    metadata: ObjectMeta,
    spec: NetworkPolicySpec,
}

#[derive(Debug, Serialize)]
struct NetworkPolicySpec {
    pod_selector: LabelSelector,
    policy_types: Vec<String>,
    ingress: Vec<NetworkPolicyIngressRule>,
    egress: Vec<NetworkPolicyEgressRule>,
}

#[derive(Debug, Serialize)]
struct Kustomization {
    api_version: String,
    kind: String,
    namespace: String,
    resources: Vec<String>,
    common_labels: HashMap<String, String>,
    common_annotations: HashMap<String, String>,
    images: Vec<ImageTag>,
    config_map_generator: Vec<serde_json::Value>,
    secret_generator: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize)]
struct ImageTag {
    name: String,
    new_tag: String,
    new_name: Option<String>,
    digest: Option<String>,
}

pub fn create_default_options(image: &str, name: &str) -> K8sDeployOptions {
    let mut labels = HashMap::new();
    labels.insert("app".to_string(), name.to_string());
    labels.insert("version".to_string(), "v1".to_string());
    labels.insert("managed-by".to_string(), "rustos-oci-builder".to_string());

    K8sDeployOptions {
        image: image.to_string(),
        name: name.to_string(),
        namespace: "default".to_string(),
        replicas: 3,
        labels,
        annotations: HashMap::new(),
        resources: ResourceRequirements {
            limits: {
                let mut m = HashMap::new();
                m.insert("cpu".to_string(), "500m".to_string());
                m.insert("memory".to_string(), "512Mi".to_string());
                m
            },
            requests: {
                let mut m = HashMap::new();
                m.insert("cpu".to_string(), "100m".to_string());
                m.insert("memory".to_string(), "128Mi".to_string());
                m
            },
        },
        env: vec![],
        env_from: vec![],
        ports: vec![ContainerPort {
            name: Some("http".to_string()),
            container_port: 8080,
            protocol: "TCP".to_string(),
            host_port: None,
            host_ip: None,
        }],
        liveness_probe: Some(Probe {
            http_get: Some(HttpGetAction {
                path: "/health".to_string(),
                port: IntOrString::Int(8080),
                host: None,
                scheme: "HTTP".to_string(),
                http_headers: vec![],
            }),
            tcp_socket: None,
            exec: None,
            grpc: None,
            initial_delay_seconds: 30,
            period_seconds: 10,
            timeout_seconds: 5,
            success_threshold: 1,
            failure_threshold: 3,
            termination_grace_period_seconds: None,
        }),
        readiness_probe: Some(Probe {
            http_get: Some(HttpGetAction {
                path: "/ready".to_string(),
                port: IntOrString::Int(8080),
                host: None,
                scheme: "HTTP".to_string(),
                http_headers: vec![],
            }),
            tcp_socket: None,
            exec: None,
            grpc: None,
            initial_delay_seconds: 5,
            period_seconds: 5,
            timeout_seconds: 3,
            success_threshold: 1,
            failure_threshold: 3,
            termination_grace_period_seconds: None,
        }),
        startup_probe: None,
        volumes: vec![],
        volume_mounts: vec![],
        security_context: PodSecurityContext {
            fs_group: Some(1000),
            fs_group_change_policy: Some("OnRootMismatch".to_string()),
            run_as_group: Some(1000),
            run_as_non_root: true,
            run_as_user: Some(1000),
            se_linux_options: None,
            supplemental_groups: vec![],
            sysctls: vec![],
            windows_options: None,
            app_armor_profile: Some(AppArmorProfile {
                type_: "RuntimeDefault".to_string(),
                localhost_profile: None,
            }),
            seccomp_profile: Some(SeccompProfile {
                type_: "RuntimeDefault".to_string(),
                localhost_profile: None,
            }),
        },
        container_security_context: ContainerSecurityContext {
            allow_privilege_escalation: Some(false),
            capabilities: Some(Capabilities {
                add: vec![],
                drop: vec!["ALL".to_string()],
            }),
            privileged: Some(false),
            proc_mount: None,
            read_only_root_filesystem: Some(true),
            run_as_group: Some(1000),
            run_as_non_root: Some(true),
            run_as_user: Some(1000),
            se_linux_options: None,
            windows_options: None,
        },
        service_account: None,
        node_selector: HashMap::new(),
        tolerations: vec![],
        affinity: None,
        service: None,
        ingress: None,
        hpa: None,
        pdb: None,
        network_policy: None,
    }
}

pub fn create_production_options(image: &str, name: &str) -> K8sDeployOptions {
    let mut opts = create_default_options(image, name);
    opts.replicas = 5;
    
    opts.hpa = Some(HpaConfig {
        name: format!("{}-hpa", name),
        min_replicas: 3,
        max_replicas: 20,
        target_cpu_utilization: Some(70),
        target_memory_utilization: Some(80),
        metrics: vec![],
        behavior: Some(HpaBehavior {
            scale_down: Some(HpaScalingRules {
                stabilization_window_seconds: Some(300),
                policies: vec![
                    HpaScalingPolicy { type_: "Percent".to_string(), value: 10, period_seconds: 60 },
                    HpaScalingPolicy { type_: "Pods".to_string(), value: 2, period_seconds: 60 },
                ],
                select_policy: "Min".to_string(),
            }),
            scale_up: Some(HpaScalingRules {
                stabilization_window_seconds: Some(0),
                policies: vec![
                    HpaScalingPolicy { type_: "Percent".to_string(), value: 100, period_seconds: 15 },
                    HpaScalingPolicy { type_: "Pods".to_string(), value: 4, period_seconds: 15 },
                ],
                select_policy: "Max".to_string(),
            }),
        }),
    });

    opts.pdb = Some(PdbConfig {
        name: format!("{}-pdb", name),
        min_available: Some(IntOrString::String("50%".to_string())),
        max_unavailable: None,
        selector: LabelSelector {
            match_labels: opts.labels.clone(),
            match_expressions: vec![],
        },
    });

    opts.network_policy = Some(NetworkPolicyConfig {
        name: format!("{}-netpol", name),
        pod_selector: LabelSelector {
            match_labels: opts.labels.clone(),
            match_expressions: vec![],
        },
        policy_types: vec!["Ingress".to_string(), "Egress".to_string()],
        ingress: vec![NetworkPolicyIngressRule {
            ports: vec![NetworkPolicyPort {
                protocol: Some("TCP".to_string()),
                port: Some(IntOrString::Int(8080)),
                end_port: None,
            }],
            from: vec![NetworkPolicyPeer {
                pod_selector: Some(LabelSelector {
                    match_labels: {
                        let mut m = HashMap::new();
                        m.insert("role".to_string(), "ingress".to_string());
                        m
                    },
                    match_expressions: vec![],
                }),
                namespace_selector: None,
                ip_block: None,
            }],
        }],
        egress: vec![NetworkPolicyEgressRule {
            ports: vec![
                NetworkPolicyPort { protocol: Some("TCP".to_string()), port: Some(IntOrString::Int(53)), end_port: None },
                NetworkPolicyPort { protocol: Some("UDP".to_string()), port: Some(IntOrString::Int(53)), end_port: None },
                NetworkPolicyPort { protocol: Some("TCP".to_string()), port: Some(IntOrString::Int(443)), end_port: None },
            ],
            to: vec![NetworkPolicyPeer {
                ip_block: Some(IPBlock { cidr: "0.0.0.0/0".to_string(), except: vec![] }),
                pod_selector: None,
                namespace_selector: None,
            }],
        }],
    });

    opts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_options() {
        let opts = create_default_options("myapp:latest", "myapp");
        assert_eq!(opts.name, "myapp");
        assert_eq!(opts.replicas, 3);
        assert!(opts.liveness_probe.is_some());
        assert!(opts.readiness_probe.is_some());
    }

    #[test]
    fn test_production_options() {
        let opts = create_production_options("myapp:latest", "myapp");
        assert_eq!(opts.replicas, 5);
        assert!(opts.hpa.is_some());
        assert!(opts.pdb.is_some());
        assert!(opts.network_policy.is_some());
    }
}