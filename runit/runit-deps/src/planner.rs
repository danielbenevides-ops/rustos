//! Startup planner for parallel service startup

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tracing::{debug, info, warn, error};
use runit_core::{Error, Result, Service, ServiceState, ControlCommand};
use crate::{DependencyResolver, ResolvedOrder};

/// Startup plan with stages
#[derive(Debug, Clone)]
pub struct StartupPlan {
    /// Stages of startup
    pub stages: Vec<StartupStage>,
    /// Total estimated time
    pub estimated_duration: Duration,
    /// Services that failed to plan
    pub failed: Vec<String>,
}

/// Startup stage - services that can start in parallel
#[derive(Debug, Clone)]
pub struct StartupStage {
    /// Services in this stage
    pub services: Vec<String>,
    /// Maximum duration for this stage
    pub timeout: Duration,
    /// Whether stage is critical (failure stops startup)
    pub critical: bool,
}

/// Startup planner for parallel service startup
pub struct StartupPlanner {
    resolver: DependencyResolver,
    max_parallel: usize,
    default_timeout: Duration,
    critical_services: HashSet<String>,
}

impl StartupPlanner {
    /// Create a new startup planner
    pub fn new(max_parallel: usize, default_timeout: Duration) -> Self {
        Self {
            resolver: DependencyResolver::new(),
            max_parallel,
            default_timeout,
            critical_services: HashSet::new(),
        }
    }

    /// Add a service
    pub fn add_service(&mut self, service: Service) -> Result<()> {
        self.resolver.add_service(service)
    }

    /// Mark a service as critical
    pub fn mark_critical(&mut self, service: &str) {
        self.critical_services.insert(service.to_string());
    }

    /// Generate startup plan
    pub fn plan(&self) -> Result<StartupPlan> {
        let resolved = self.resolver.resolve()?;
        let mut stages = Vec::new();
        let mut total_duration = Duration::from_secs(0);

        for group in resolved.parallel_groups {
            // Calculate timeout for this group (max of individual timeouts)
            let mut stage_timeout = self.default_timeout;
            for service in &group {
                if let Some(svc) = self.resolver.services.get(service) {
                    stage_timeout = stage_timeout.max(svc.run.start_timeout);
                }
            }

            let critical = group.iter().any(|s| self.critical_services.contains(s));
            
            stages.push(StartupStage {
                services: group,
                timeout: stage_timeout,
                critical,
            });
            
            total_duration += stage_timeout;
        }

        Ok(StartupPlan {
            stages,
            estimated_duration: total_duration,
            failed: resolved.missing,
        })
    }

    /// Execute startup plan
    pub async fn execute<F, Fut>(&self, plan: &StartupPlan, mut start_fn: F) -> Result<Vec<String>>
    where
        F: FnMut(&str) -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        let semaphore = Arc::new(Semaphore::new(self.max_parallel));
        let mut started = Vec::new();
        let mut failed = Vec::new();

        for (stage_idx, stage) in plan.stages.iter().enumerate() {
            info!("Starting stage {} with {} services", stage_idx + 1, stage.services.len());
            
            let mut handles = Vec::new();
            
            for service in &stage.services {
                let permit = semaphore.clone().acquire_owned().await.unwrap();
                let service = service.clone();
                let timeout_duration = stage.timeout;
                let critical = stage.critical;
                
                let handle = tokio::spawn(async move {
                    let _permit = permit; // Hold permit until done
                    
                    match timeout(timeout_duration, start_fn(&service)).await {
                        Ok(Ok(_)) => {
                            info!("Service {} started successfully", service);
                            Ok(service)
                        }
                        Ok(Err(e)) => {
                            error!("Service {} failed to start: {}", service, e);
                            Err((service, e, critical))
                        }
                        Err(_) => {
                            error!("Service {} timed out after {:?}", service, timeout_duration);
                            Err((service, Error::Timeout(format!("Startup timeout for {}", service)), critical))
                        }
                    }
                });
                
                handles.push(handle);
            }

            // Wait for all services in this stage
            for handle in handles {
                match handle.await {
                    Ok(Ok(service)) => started.push(service),
                    Ok(Err((service, e, critical))) => {
                        failed.push(service.clone());
                        if critical {
                            return Err(Error::Supervision(format!(
                                "Critical service {} failed: {}", service, e
                            )));
                        }
                    }
                    Err(e) => {
                        error!("Task join error: {}", e);
                    }
                }
            }
        }

        if !failed.is_empty() {
            warn!("{} services failed to start: {:?}", failed.len(), failed);
        }

        Ok(started)
    }
}

/// Shutdown planner
pub struct ShutdownPlanner {
    resolver: DependencyResolver,
    max_parallel: usize,
    default_timeout: Duration,
}

impl ShutdownPlanner {
    /// Create a new shutdown planner
    pub fn new(max_parallel: usize, default_timeout: Duration) -> Self {
        Self {
            resolver: DependencyResolver::new(),
            max_parallel,
            default_timeout,
        }
    }

    /// Add a service
    pub fn add_service(&mut self, service: Service) -> Result<()> {
        self.resolver.add_service(service)
    }

    /// Generate shutdown plan
    pub fn plan(&self, running: &[String]) -> Result<StartupPlan> {
        // Reverse the startup order for shutdown
        let mut shutdown_order = self.resolver.resolve()?.shutdown_order;
        shutdown_order.retain(|s| running.contains(s));
        
        // Group by dependency level for parallel shutdown
        let mut stages = Vec::new();
        let mut remaining: HashSet<_> = shutdown_order.iter().cloned().collect();
        let mut stopped = HashSet::new();

        while !remaining.is_empty() {
            let mut current_group = Vec::new();
            
            for service in &shutdown_order {
                if remaining.contains(service) {
                    // Can stop if no running dependents need it
                    if self.resolver.can_stop(service, &remaining) {
                        current_group.push(service.clone());
                    }
                }
            }

            if current_group.is_empty() {
                // Force stop remaining
                if let Some(next) = remaining.iter().next().cloned() {
                    current_group.push(next);
                }
            }

            for svc in &current_group {
                remaining.remove(svc);
                stopped.insert(svc.clone());
            }
            
            let timeout = current_group.iter()
                .filter_map(|s| self.resolver.services.get(s))
                .map(|s| s.run.stop_timeout)
                .max()
                .unwrap_or(self.default_timeout);
            
            stages.push(StartupStage {
                services: current_group,
                timeout,
                critical: false,
            });
        }

        Ok(StartupPlan {
            stages,
            estimated_duration: stages.iter().map(|s| s.timeout).sum(),
            failed: Vec::new(),
        })
    }

    /// Execute shutdown plan
    pub async fn execute<F, Fut>(&self, plan: &StartupPlan, mut stop_fn: F) -> Result<Vec<String>>
    where
        F: FnMut(&str) -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        let semaphore = Arc::new(Semaphore::new(self.max_parallel));
        let mut stopped = Vec::new();

        for (stage_idx, stage) in plan.stages.iter().enumerate() {
            info!("Stopping stage {} with {} services", stage_idx + 1, stage.services.len());
            
            let mut handles = Vec::new();
            
            for service in &stage.services {
                let permit = semaphore.clone().acquire_owned().await.unwrap();
                let service = service.clone();
                let timeout_duration = stage.timeout;
                
                let handle = tokio::spawn(async move {
                    let _permit = permit;
                    
                    match timeout(timeout_duration, stop_fn(&service)).await {
                        Ok(Ok(_)) => {
                            info!("Service {} stopped successfully", service);
                            Ok(service)
                        }
                        Ok(Err(e)) => {
                            error!("Service {} failed to stop: {}", service, e);
                            Err(service)
                        }
                        Err(_) => {
                            error!("Service {} timed out during stop", service);
                            Err(service)
                        }
                    }
                });
                
                handles.push(handle);
            }

            for handle in handles {
                if let Ok(Ok(service)) = handle.await {
                    stopped.push(service);
                }
            }
        }

        Ok(stopped)
    }
}

/// Service dependency analyzer
pub struct DependencyAnalyzer {
    resolver: DependencyResolver,
}

impl DependencyAnalyzer {
    /// Create a new analyzer
    pub fn new(resolver: DependencyResolver) -> Self {
        Self { resolver }
    }

    /// Analyze service criticality
    pub fn criticality(&self, service: &str) -> ServiceCriticality {
        let mut criticality = ServiceCriticality::default();
        
        if let Ok(deps) = self.resolver.transitive_dependencies(service) {
            criticality.dependency_count = deps.len();
        }
        
        if let Ok(dependents) = self.resolver.transitive_dependents(service) {
            criticality.dependent_count = dependents.len();
            criticality.is_leaf = dependents.is_empty();
            criticality.is_root = criticality.dependency_count == 0;
        }
        
        // Calculate fan-in/fan-out
        criticality.fan_in = criticality.dependency_count;
        criticality.fan_out = criticality.dependent_count;
        
        criticality
    }

    /// Find bottleneck services (many dependents)
    pub fn bottlenecks(&self, threshold: usize) -> Vec<String> {
        self.resolver.services.keys()
            .filter(|s| {
                self.resolver.transitive_dependents(s).map(|d| d.len()).unwrap_or(0) >= threshold
            })
            .cloned()
            .collect()
    }

    /// Find isolated services (no dependencies)
    pub fn isolated(&self) -> Vec<String> {
        self.resolver.services.keys()
            .filter(|s| {
                let svc = self.resolver.services.get(*s).unwrap();
                svc.run.requires.is_empty() && 
                svc.run.dependencies.is_empty() && 
                svc.run.after.is_empty() &&
                svc.run.wants.is_empty()
            })
            .cloned()
            .collect()
    }

    /// Get dependency depth for each service
    pub fn dependency_depths(&self) -> HashMap<String, usize> {
        let mut depths = HashMap::new();
        
        for service in self.resolver.services.keys() {
            depths.insert(service.clone(), self.compute_depth(service, &mut HashSet::new()));
        }
        
        depths
    }

    fn compute_depth(&self, service: &str, visited: &mut HashSet<String>) -> usize {
        if !visited.insert(service.to_string()) {
            return 0; // Cycle
        }
        
        let mut max_depth = 0;
        if let Some(svc) = self.resolver.services.get(service) {
            for dep in &svc.run.requires {
                max_depth = max_depth.max(1 + self.compute_depth(dep, visited));
            }
            for dep in &svc.run.dependencies {
                max_depth = max_depth.max(1 + self.compute_depth(dep, visited));
            }
            for dep in &svc.run.after {
                max_depth = max_depth.max(1 + self.compute_depth(dep, visited));
            }
        }
        max_depth
    }

    /// Generate dependency report
    pub fn report(&self) -> DependencyReport {
        let mut report = DependencyReport::default();
        
        report.total_services = self.resolver.services.len();
        report.isolated_services = self.isolated();
        report.bottlenecks = self.bottlenecks(3);
        
        for service in self.resolver.services.keys() {
            let crit = self.criticality(service);
            report.criticality.insert(service.clone(), crit);
        }
        
        report.depths = self.dependency_depths();
        
        // Find longest chain
        if let Some((svc, depth)) = report.depths.iter().max_by_key(|(_, d)| *d) {
            report.longest_chain = svc.clone();
            report.max_depth = *depth;
        }
        
        report
    }
}

/// Service criticality metrics
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ServiceCriticality {
    /// Number of dependencies
    pub dependency_count: usize,
    /// Number of dependents
    pub dependent_count: usize,
    /// Whether service has no dependents
    pub is_leaf: bool,
    /// Whether service has no dependencies
    pub is_root: bool,
    /// Fan-in (incoming edges)
    pub fan_in: usize,
    /// Fan-out (outgoing edges)
    pub fan_out: usize,
}

/// Dependency analysis report
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct DependencyReport {
    /// Total number of services
    pub total_services: usize,
    /// Isolated services (no deps)
    pub isolated_services: Vec<String>,
    /// Bottleneck services (many dependents)
    pub bottlenecks: Vec<String>,
    /// Criticality per service
    pub criticality: HashMap<String, ServiceCriticality>,
    /// Dependency depths
    pub depths: HashMap<String, usize>,
    /// Longest dependency chain
    pub longest_chain: String,
    /// Maximum depth
    pub max_depth: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use runit_core::Service;
    use std::time::Duration;

    #[test]
    fn test_startup_planner() {
        let mut planner = StartupPlanner::new(2, Duration::from_secs(10));
        
        let mut svc_a = Service::new("a");
        svc_a.run.command = "echo a".to_string();
        
        let mut svc_b = Service::new("b");
        svc_b.run.command = "echo b".to_string();
        svc_b.run.requires.push("a".to_string());
        
        let mut svc_c = Service::new("c");
        svc_c.run.command = "echo c".to_string();
        svc_c.run.requires.push("a".to_string());
        
        planner.add_service(svc_a).unwrap();
        planner.add_service(svc_b).unwrap();
        planner.add_service(svc_c).unwrap();
        
        let plan = planner.plan().unwrap();
        assert_eq!(plan.stages.len(), 2);
        assert_eq!(plan.stages[0].services, vec!["a"]);
        assert!(plan.stages[1].services.contains(&"b".to_string()));
        assert!(plan.stages[1].services.contains(&"c".to_string()));
    }

    #[test]
    fn test_shutdown_planner() {
        let mut planner = ShutdownPlanner::new(2, Duration::from_secs(10));
        
        let mut svc_a = Service::new("a");
        svc_a.run.command = "echo a".to_string();
        
        let mut svc_b = Service::new("b");
        svc_b.run.command = "echo b".to_string();
        svc_b.run.requires.push("a".to_string());
        
        planner.add_service(svc_a).unwrap();
        planner.add_service(svc_b).unwrap();
        
        let plan = planner.plan(&["a", "b"]).unwrap();
        // Shutdown order: b then a
        assert_eq!(plan.stages[0].services, vec!["b"]);
        assert_eq!(plan.stages[1].services, vec!["a"]);
    }

    #[test]
    fn test_dependency_analyzer() {
        let mut resolver = DependencyResolver::new();
        
        let mut svc_a = Service::new("a");
        svc_a.run.command = "echo a".to_string();
        
        let mut svc_b = Service::new("b");
        svc_b.run.command = "echo b".to_string();
        svc_b.run.requires.push("a".to_string());
        
        let mut svc_c = Service::new("c");
        svc_c.run.command = "echo c".to_string();
        svc_c.run.requires.push("b".to_string());
        
        resolver.add_service(svc_a).unwrap();
        resolver.add_service(svc_b).unwrap();
        resolver.add_service(svc_c).unwrap();
        
        let analyzer = DependencyAnalyzer::new(resolver);
        let report = analyzer.report();
        
        assert_eq!(report.total_services, 3);
        assert_eq!(report.max_depth, 2);
        assert_eq!(report.longest_chain, "c");
        assert!(report.isolated_services.contains(&"a".to_string()));
    }
}