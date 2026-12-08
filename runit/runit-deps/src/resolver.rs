//! Dependency resolver for runit

use std::collections::{HashMap, HashSet, VecDeque};
use petgraph::graph::NodeIndex;
use petgraph::Direction;
use runit_core::{Error, Result, Service};
use crate::{DependencyGraph, DependencyType};

/// Resolved dependency order with metadata
#[derive(Debug, Clone)]
pub struct ResolvedOrder {
    /// Services in startup order
    pub startup_order: Vec<String>,
    /// Services in shutdown order
    pub shutdown_order: Vec<String>,
    /// Parallel groups for startup (services that can start together)
    pub parallel_groups: Vec<Vec<String>>,
    /// Required services for each service
    pub required_by: HashMap<String, Vec<String>>,
    /// Missing dependencies
    pub missing: Vec<String>,
    /// Circular dependencies
    pub circular: Vec<Vec<String>>,
}

/// Dependency resolver
pub struct DependencyResolver {
    graph: DependencyGraph,
    services: HashMap<String, Service>,
}

impl DependencyResolver {
    /// Create a new resolver
    pub fn new() -> Self {
        Self {
            graph: DependencyGraph::new(),
            services: HashMap::new(),
        }
    }

    /// Add a service
    pub fn add_service(&mut self, service: Service) -> Result<()> {
        let name = service.name.clone();
        self.graph.add_service(&service)?;
        self.services.insert(name, service);
        Ok(())
    }

    /// Add multiple services
    pub fn add_services(&mut self, services: Vec<Service>) -> Result<()> {
        for service in services {
            self.add_service(service)?;
        }
        Ok(())
    }

    /// Resolve all dependencies
    pub fn resolve(&self) -> Result<ResolvedOrder> {
        // Check for cycles
        let circular = self.graph.find_cycles();
        if !circular.is_empty() {
            return Err(Error::Dependency(runit_core::error::DependencyError::Circular(
                format!("Circular dependencies: {:?}", circular)
            )));
        }

        // Find missing dependencies
        let mut missing = Vec::new();
        for (name, service) in &self.services {
            for dep in &service.run.requires {
                if !self.services.contains_key(dep) {
                    missing.push(format!("{} requires missing service: {}", name, dep));
                }
            }
            for dep in &service.run.dependencies {
                if !self.services.contains_key(dep) {
                    missing.push(format!("{} depends on missing service: {}", name, dep));
                }
            }
        }

        // Get topological order
        let startup_order = self.graph.topological_order()?;
        
        // Compute parallel groups
        let parallel_groups = self.compute_parallel_groups(&startup_order);
        
        // Compute reverse order for shutdown
        let mut shutdown_order = startup_order.clone();
        shutdown_order.reverse();

        // Compute required_by map
        let mut required_by = HashMap::new();
        for (name, service) in &self.services {
            for dep in &service.run.requires {
                required_by.entry(dep.clone()).or_insert_with(Vec::new).push(name.clone());
            }
        }

        Ok(ResolvedOrder {
            startup_order,
            shutdown_order,
            parallel_groups,
            required_by,
            missing,
            circular,
        })
    }

    /// Compute parallel startup groups
    fn compute_parallel_groups(&self, order: &[String]) -> Vec<Vec<String>> {
        let mut groups = Vec::new();
        let mut remaining: HashSet<_> = order.iter().cloned().collect();
        let mut completed = HashSet::new();

        while !remaining.is_empty() {
            let mut current_group = Vec::new();
            
            // Find all services whose dependencies are satisfied
            for service in &order {
                if remaining.contains(service) {
                    let deps_satisfied = self.dependencies_satisfied(service, &completed);
                    if deps_satisfied {
                        current_group.push(service.clone());
                    }
                }
            }

            if current_group.is_empty() {
                // Should not happen if no cycles, but handle anyway
                if let Some(next) = remaining.iter().next().cloned() {
                    current_group.push(next);
                }
            }

            // Move current group from remaining to completed
            for svc in &current_group {
                remaining.remove(svc);
                completed.insert(svc.clone());
            }
            
            groups.push(current_group);
        }

        groups
    }

    /// Check if all hard dependencies of a service are satisfied
    fn dependencies_satisfied(&self, service: &str, completed: &HashSet<String>) -> bool {
        if let Some(svc) = self.services.get(service) {
            for dep in &svc.run.requires {
                if !completed.contains(dep) {
                    return false;
                }
            }
            for dep in &svc.run.dependencies {
                if !completed.contains(dep) {
                    return false;
                }
            }
            for dep in &svc.run.after {
                if !completed.contains(dep) {
                    return false;
                }
            }
        }
        true
    }

    /// Get services that can start in parallel (no dependencies between them)
    pub fn parallel_startable(&self, started: &HashSet<String>) -> Vec<String> {
        let mut startable = Vec::new();
        
        for (name, service) in &self.services {
            if started.contains(name) {
                continue;
            }
            
            // Check if all required dependencies are started
            let mut can_start = true;
            for dep in &service.run.requires {
                if !started.contains(dep) {
                    can_start = false;
                    break;
                }
            }
            for dep in &service.run.dependencies {
                if !started.contains(dep) {
                    can_start = false;
                    break;
                }
            }
            for dep in &service.run.after {
                if !started.contains(dep) {
                    can_start = false;
                    break;
                }
            }
            
            // Check conflicts
            for dep in &service.run.conflicts {
                if started.contains(dep) {
                    can_start = false;
                    break;
                }
            }
            
            if can_start {
                startable.push(name.clone());
            }
        }
        
        startable
    }

    /// Get shutdown order for a subset of services
    pub fn shutdown_order(&self, services: &[String]) -> Vec<String> {
        let mut subgraph = DependencyGraph::new();
        
        // Add only the specified services
        for name in services {
            if let Some(svc) = self.services.get(name) {
                let _ = subgraph.add_service(svc);
            }
        }
        
        subgraph.reverse_topological_order().unwrap_or_default()
    }

    /// Check if a service can be stopped (no dependents running)
    pub fn can_stop(&self, service: &str, running: &HashSet<String>) -> bool {
        if let Ok(dependents) = self.graph.dependents(service) {
            for dep in dependents {
                if running.contains(&dep) {
                    // Check if it's a hard dependency
                    if matches!(self.graph.edge_type(&dep, service), Some(DependencyType::Requires)) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Get all transitive dependencies
    pub fn transitive_dependencies(&self, service: &str) -> Result<Vec<String>> {
        let mut deps = Vec::new();
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        
        if let Some(svc) = self.services.get(service) {
            for dep in &svc.run.requires {
                queue.push_back(dep.clone());
            }
            for dep in &svc.run.dependencies {
                queue.push_back(dep.clone());
            }
            for dep in &svc.run.after {
                queue.push_back(dep.clone());
            }
        }
        
        while let Some(dep) = queue.pop_front() {
            if visited.insert(dep.clone()) {
                deps.push(dep.clone());
                
                if let Some(svc) = self.services.get(&dep) {
                    for d in &svc.run.requires {
                        queue.push_back(d.clone());
                    }
                    for d in &svc.run.dependencies {
                        queue.push_back(d.clone());
                    }
                    for d in &svc.run.after {
                        queue.push_back(d.clone());
                    }
                }
            }
        }
        
        Ok(deps)
    }

    /// Get all transitive dependents
    pub fn transitive_dependents(&self, service: &str) -> Result<Vec<String>> {
        let mut deps = Vec::new();
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        
        if let Ok(direct) = self.graph.dependents(service) {
            for dep in direct {
                queue.push_back(dep);
            }
        }
        
        while let Some(dep) = queue.pop_front() {
            if visited.insert(dep.clone()) {
                deps.push(dep.clone());
                
                if let Ok(direct) = self.graph.dependents(&dep) {
                    for d in direct {
                        queue.push_back(d);
                    }
                }
            }
        }
        
        Ok(deps)
    }
}

impl Default for DependencyResolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runit_core::Service;

    #[test]
    fn test_resolver() {
        let mut resolver = DependencyResolver::new();
        
        let mut svc_a = Service::new("a");
        svc_a.run.command = "echo a".to_string();
        
        let mut svc_b = Service::new("b");
        svc_b.run.command = "echo b".to_string();
        svc_b.run.requires.push("a".to_string());
        
        let mut svc_c = Service::new("c");
        svc_c.run.command = "echo c".to_string();
        svc_c.run.requires.push("a".to_string());
        
        resolver.add_service(svc_a).unwrap();
        resolver.add_service(svc_b).unwrap();
        resolver.add_service(svc_c).unwrap();
        
        let order = resolver.resolve().unwrap();
        assert_eq!(order.startup_order[0], "a");
        assert!(order.startup_order.contains(&"b".to_string()));
        assert!(order.startup_order.contains(&"c".to_string()));
        
        // b and c can start in parallel after a
        assert_eq!(order.parallel_groups.len(), 2);
        assert_eq!(order.parallel_groups[0], vec!["a"]);
        assert!(order.parallel_groups[1].contains(&"b".to_string()));
        assert!(order.parallel_groups[1].contains(&"c".to_string()));
    }

    #[test]
    fn test_missing_dependency() {
        let mut resolver = DependencyResolver::new();
        
        let mut svc_a = Service::new("a");
        svc_a.run.command = "echo a".to_string();
        svc_a.run.requires.push("missing".to_string());
        
        resolver.add_service(svc_a).unwrap();
        
        let result = resolver.resolve();
        assert!(result.is_err()); // Missing dependency causes error
    }

    #[test]
    fn test_parallel_startable() {
        let mut resolver = DependencyResolver::new();
        
        let mut svc_a = Service::new("a");
        svc_a.run.command = "echo a".to_string();
        
        let mut svc_b = Service::new("b");
        svc_b.run.command = "echo b".to_string();
        svc_b.run.requires.push("a".to_string());
        
        let mut svc_c = Service::new("c");
        svc_c.run.command = "echo c".to_string();
        
        resolver.add_service(svc_a).unwrap();
        resolver.add_service(svc_b).unwrap();
        resolver.add_service(svc_c).unwrap();
        
        let mut started = std::collections::HashSet::new();
        let startable = resolver.parallel_startable(&started);
        assert!(startable.contains(&"a".to_string()));
        assert!(startable.contains(&"c".to_string()));
        assert!(!startable.contains(&"b".to_string()));
        
        started.insert("a".to_string());
        let startable = resolver.parallel_startable(&started);
        assert!(startable.contains(&"b".to_string()));
        assert!(startable.contains(&"c".to_string()));
    }
}