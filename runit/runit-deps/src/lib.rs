//! Service dependency graph for runit
//!
//! Provides topological sorting, cycle detection, and parallel startup ordering
//! for service dependencies.

pub mod graph;
pub mod resolver;
pub mod planner;

pub use graph::{DependencyGraph, DependencyEdge, DependencyType};
pub use resolver::{DependencyResolver, ResolvedOrder};
pub use planner::{StartupPlanner, StartupPlan, StartupStage};

use runit_core::{Error, Result, Service};
use std::collections::HashMap;
use std::sync::Arc;
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::algo::{toposort, is_cyclic_directed};
use petgraph::visit::EdgeRef;
use indexmap::IndexMap;

/// Dependency graph for services
pub struct DependencyGraph {
    /// Directed graph of services
    graph: DiGraph<String, DependencyEdge>,
    /// Map from service name to node index
    nodes: IndexMap<String, NodeIndex>,
}

impl DependencyGraph {
    /// Create a new empty dependency graph
    pub fn new() -> Self {
        Self {
            graph: DiGraph::new(),
            nodes: IndexMap::new(),
        }
    }

    /// Add a service to the graph
    pub fn add_service(&mut self, service: &Service) -> Result<()> {
        let name = service.name.clone();
        
        // Add node if not exists
        let node = if let Some(&node) = self.nodes.get(&name) {
            node
        } else {
            let node = self.graph.add_node(name.clone());
            self.nodes.insert(name.clone(), node);
            node
        };

        // Add dependency edges
        for dep in &service.run.dependencies {
            self.add_edge(&name, dep, DependencyType::Requires)?;
        }
        for dep in &service.run.requires {
            self.add_edge(&name, dep, DependencyType::Requires)?;
        }
        for dep in &service.run.wants {
            self.add_edge(&name, dep, DependencyType::Wants)?;
        }
        for dep in &service.run.after {
            self.add_edge(&name, dep, DependencyType::After)?;
        }
        for dep in &service.run.before {
            self.add_edge(dep, &name, DependencyType::Before)?;
        }
        for dep in &service.run.conflicts {
            self.add_edge(&name, dep, DependencyType::Conflicts)?;
        }

        Ok(())
    }

    /// Add a dependency edge
    fn add_edge(&mut self, from: &str, to: &str, dep_type: DependencyType) -> Result<()> {
        let from_node = *self.nodes.get(from).ok_or_else(|| 
            Error::ServiceNotFound(from.to_string()))?;
        let to_node = *self.nodes.get(to).ok_or_else(|| 
            Error::ServiceNotFound(to.to_string()))?;

        // Check if edge already exists
        if self.graph.find_edge(from_node, to_node).is_none() {
            self.graph.add_edge(from_node, to_node, DependencyEdge { dep_type });
        }
        Ok(())
    }

    /// Check for cycles
    pub fn has_cycles(&self) -> bool {
        is_cyclic_directed(&self.graph)
    }

    /// Find cycles in the graph
    pub fn find_cycles(&self) -> Vec<Vec<String>> {
        let mut cycles = Vec::new();
        let mut visited = std::collections::HashSet::new();
        let mut rec_stack = std::collections::HashSet::new();
        let mut path = Vec::new();

        fn dfs(
            graph: &DiGraph<String, DependencyEdge>,
            node: NodeIndex,
            visited: &mut std::collections::HashSet<NodeIndex>,
            rec_stack: &mut std::collections::HashSet<NodeIndex>,
            path: &mut Vec<NodeIndex>,
            cycles: &mut Vec<Vec<String>>,
        ) {
            visited.insert(node);
            rec_stack.insert(node);
            path.push(node);

            for edge in graph.edges(node) {
                let target = edge.target();
                if !visited.contains(&target) {
                    dfs(graph, target, visited, rec_stack, path, cycles);
                } else if rec_stack.contains(&target) {
                    // Found a cycle
                    let cycle_start = path.iter().position(|&n| n == target).unwrap();
                    let cycle: Vec<String> = path[cycle_start..]
                        .iter()
                        .map(|n| graph[*n].clone())
                        .collect();
                    cycles.push(cycle);
                }
            }

            path.pop();
            rec_stack.remove(node);
        }

        for node in self.graph.node_indices() {
            if !visited.contains(&node) {
                dfs(&self.graph, node, &mut visited, &mut rec_stack, &mut path, &mut cycles);
            }
        }

        cycles
    }

    /// Get topological order (for startup)
    pub fn topological_order(&self) -> Result<Vec<String>> {
        if self.has_cycles() {
            let cycles = self.find_cycles();
            return Err(Error::Dependency(runit_core::error::DependencyError::Circular(
                format!("Circular dependency detected: {:?}", cycles)
            )));
        }

        let order = toposort(&self.graph, None)
            .map_err(|_| Error::Dependency(runit_core::error::DependencyError::Circular(
                "Topological sort failed".to_string()
            )))?;

        Ok(order.into_iter().map(|n| self.graph[n].clone()).collect())
    }

    /// Get reverse topological order (for shutdown)
    pub fn reverse_topological_order(&self) -> Result<Vec<String>> {
        let mut order = self.topological_order()?;
        order.reverse();
        Ok(order)
    }

    /// Get dependencies of a service
    pub fn dependencies(&self, service: &str) -> Result<Vec<String>> {
        let node = *self.nodes.get(service).ok_or_else(|| 
            Error::ServiceNotFound(service.to_string()))?;
        
        Ok(self.graph.edges_directed(node, petgraph::Direction::Outgoing)
            .map(|e| self.graph[e.target()].clone())
            .collect())
    }

    /// Get dependents of a service (services that depend on it)
    pub fn dependents(&self, service: &str) -> Result<Vec<String>> {
        let node = *self.nodes.get(service).ok_or_else(|| 
            Error::ServiceNotFound(service.to_string()))?;
        
        Ok(self.graph.edges_directed(node, petgraph::Direction::Incoming)
            .map(|e| self.graph[e.source()].clone())
            .collect())
    }

    /// Get all nodes
    pub fn services(&self) -> Vec<String> {
        self.graph.node_indices().map(|n| self.graph[n].clone()).collect()
    }

    /// Get edge type between two services
    pub fn edge_type(&self, from: &str, to: &str) -> Option<DependencyType> {
        let from_node = self.nodes.get(from)?;
        let to_node = self.nodes.get(to)?;
        self.graph.find_edge(*from_node, *to_node)
            .map(|e| self.graph[e].dep_type)
    }

    /// Check if service A depends on service B (transitively)
    pub fn depends_on(&self, service: &str, dependency: &str) -> Result<bool> {
        let start = *self.nodes.get(service).ok_or_else(|| 
            Error::ServiceNotFound(service.to_string()))?;
        let target = *self.nodes.get(dependency).ok_or_else(|| 
            Error::ServiceNotFound(dependency.to_string()))?;

        // BFS to find path
        let mut queue = std::collections::VecDeque::new();
        let mut visited = std::collections::HashSet::new();
        queue.push_back(start);
        visited.insert(start);

        while let Some(node) = queue.pop_front() {
            if node == target {
                return Ok(true);
            }
            for edge in self.graph.edges(node) {
                let next = edge.target();
                if !visited.contains(&next) {
                    visited.insert(next);
                    queue.push_back(next);
                }
            }
        }

        Ok(false)
    }

    /// Get strongly connected components
    pub fn strongly_connected_components(&self) -> Vec<Vec<String>> {
        let sccs = petgraph::algo::kosaraju_scc(&self.graph);
        sccs.into_iter()
            .map(|component| component.into_iter().map(|n| self.graph[n].clone()).collect())
            .filter(|c: &Vec<String>| c.len() > 1)
            .collect()
    }
}

impl Default for DependencyGraph {
    fn default() -> Self {
        Self::new()
    }
}

/// Dependency edge with type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DependencyEdge {
    /// Type of dependency
    pub dep_type: DependencyType,
}

/// Type of dependency
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DependencyType {
    /// Hard requirement - must be active
    Requires,
    /// Soft requirement - start if available
    Wants,
    /// Ordering - start after
    After,
    /// Ordering - start before
    Before,
    /// Conflict - cannot run together
    Conflicts,
}

impl DependencyType {
    /// Check if this is a hard dependency
    pub fn is_hard(self) -> bool {
        matches!(self, DependencyType::Requires)
    }

    /// Check if this is an ordering dependency
    pub fn is_ordering(self) -> bool {
        matches!(self, DependencyType::After | DependencyType::Before)
    }

    /// Check if this is a conflict
    pub fn is_conflict(self) -> bool {
        matches!(self, DependencyType::Conflicts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runit_core::Service;

    #[test]
    fn test_simple_dependency() {
        let mut graph = DependencyGraph::new();
        
        let mut svc_a = Service::new("a");
        svc_a.run.command = "echo a".to_string();
        
        let mut svc_b = Service::new("b");
        svc_b.run.command = "echo b".to_string();
        svc_b.run.requires.push("a".to_string());
        
        graph.add_service(&svc_a).unwrap();
        graph.add_service(&svc_b).unwrap();
        
        let order = graph.topological_order().unwrap();
        assert_eq!(order, vec!["a", "b"]);
    }

    #[test]
    fn test_cycle_detection() {
        let mut graph = DependencyGraph::new();
        
        let mut svc_a = Service::new("a");
        svc_a.run.command = "echo a".to_string();
        svc_a.run.requires.push("b".to_string());
        
        let mut svc_b = Service::new("b");
        svc_b.run.command = "echo b".to_string();
        svc_b.run.requires.push("a".to_string());
        
        graph.add_service(&svc_a).unwrap();
        graph.add_service(&svc_b).unwrap();
        
        assert!(graph.has_cycles());
        let cycles = graph.find_cycles();
        assert!(!cycles.is_empty());
    }

    #[test]
    fn test_soft_dependency() {
        let mut graph = DependencyGraph::new();
        
        let mut svc_a = Service::new("a");
        svc_a.run.command = "echo a".to_string();
        
        let mut svc_b = Service::new("b");
        svc_b.run.command = "echo b".to_string();
        svc_b.run.wants.push("a".to_string());
        
        graph.add_service(&svc_a).unwrap();
        graph.add_service(&svc_b).unwrap();
        
        // Soft dependency doesn't enforce ordering in topological sort
        let order = graph.topological_order().unwrap();
        assert!(order.contains(&"a".to_string()));
        assert!(order.contains(&"b".to_string()));
    }

    #[test]
    fn test_conflict() {
        let mut graph = DependencyGraph::new();
        
        let mut svc_a = Service::new("a");
        svc_a.run.command = "echo a".to_string();
        svc_a.run.conflicts.push("b".to_string());
        
        let mut svc_b = Service::new("b");
        svc_b.run.command = "echo b".to_string();
        
        graph.add_service(&svc_a).unwrap();
        graph.add_service(&svc_b).unwrap();
        
        assert_eq!(graph.edge_type("a", "b"), Some(DependencyType::Conflicts));
    }
}