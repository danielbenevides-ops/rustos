//! Tree inspector implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{AccessibleObjectInfo, AccessibilityTree, TreeNode};
use crate::config::TreeInspectorConfig;
use crate::traits::{TreeInspector, FindCriteria};
use tracing::{debug, info};

/// Tree inspector implementation
pub struct TreeInspectorImpl {
    config: Arc<RwLock<TreeInspectorConfig>>,
    tree: Arc<RwLock<Option<AccessibilityTree>>>,
    running: Arc<RwLock<bool>>,
}

impl TreeInspectorImpl {
    /// Create a new tree inspector
    pub fn new() -> Self {
        Self {
            config: Arc::new(RwLock::new(TreeInspectorConfig::default())),
            tree: Arc::new(RwLock::new(None)),
            running: Arc::new(RwLock::new(false)),
        }
    }
}

#[async_trait::async_trait]
impl TreeInspector for TreeInspectorImpl {
    async fn initialize(&self, config: &TreeInspectorConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("Tree inspector initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        // Build initial tree
        self.build_tree().await?;
        
        info!("Tree inspector started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Tree inspector stopped");
        Ok(())
    }

    async fn get_tree(&self, root: Option<&str>) -> Result<AccessibilityTree> {
        if let Some(tree) = self.tree.read().await.as_ref() {
            Ok(tree.clone())
        } else {
            self.build_tree().await
        }
    }

    async fn get_subtree(&self, path: &str, depth: usize) -> Result<AccessibilityTree> {
        let tree = self.get_tree(None).await?;
        
        // Filter tree to subtree
        let mut nodes = HashMap::new();
        self.collect_subtree(&tree.nodes, path, depth, &mut nodes);
        
        Ok(AccessibilityTree {
            root: path.to_string(),
            nodes,
        })
    }

    async fn find_object(&self, criteria: FindCriteria) -> Result<Vec<String>> {
        let tree = self.get_tree(None).await?;
        let mut results = Vec::new();
        
        for (path, node) in &tree.nodes {
            if self.matches_criteria(&node.info, &criteria) {
                results.push(path.clone());
                if let Some(max) = criteria.max_results {
                    if results.len() >= max {
                        break;
                    }
                }
            }
        }
        
        Ok(results)
    }
}

impl TreeInspectorImpl {
    /// Build accessibility tree
    async fn build_tree(&self) -> Result<AccessibilityTree> {
        // In reality, would query AT-SPI for the full tree
        // For now, return mock tree
        let mut nodes = HashMap::new();
        
        let root = TreeNode {
            path: "/org/a11y/root".to_string(),
            info: AccessibleObjectInfo {
                path: "/org/a11y/root".to_string(),
                name: Some("Desktop".to_string()),
                description: None,
                role: a11y_core::types::AccessibleRole::DesktopFrame,
                states: vec![],
                relations: vec![],
                bounds: Some(a11y_core::types::Rectangle { x: 0, y: 0, width: 1920, height: 1080 }),
                parent: None,
                children: vec!["/org/a11y/window1".to_string()],
                application: None,
                window_title: None,
                attributes: HashMap::new(),
            },
            children: vec!["/org/a11y/window1".to_string()],
            expanded: true,
        };
        
        nodes.insert(root.path.clone(), root);
        
        let tree = AccessibilityTree {
            root: "/org/a11y/root".to_string(),
            nodes,
        };
        
        *self.tree.write().await = Some(tree.clone());
        Ok(tree)
    }

    fn collect_subtree(
        &self,
        all_nodes: &HashMap<String, TreeNode>,
        path: &str,
        depth: usize,
        result: &mut HashMap<String, TreeNode>,
    ) {
        if depth == 0 {
            return;
        }
        
        if let Some(node) = all_nodes.get(path) {
            result.insert(path.to_string(), node.clone());
            
            for child_path in &node.children {
                self.collect_subtree(all_nodes, child_path, depth - 1, result);
            }
        }
    }

    fn matches_criteria(&self, info: &AccessibleObjectInfo, criteria: &FindCriteria) -> bool {
        if let Some(name_contains) = &criteria.name_contains {
            if info.name.as_ref().map_or(true, |n| !n.to_lowercase().contains(&name_contains.to_lowercase())) {
                return false;
            }
        }
        
        if let Some(role) = &criteria.role {
            if format!("{:?}", info.role) != *role {
                return false;
            }
        }
        
        if let Some(state) = &criteria.state {
            if !info.states.iter().any(|s| format!("{:?}", s) == *state) {
                return false;
            }
        }
        
        if let Some((key, value)) = &criteria.attribute {
            if info.attributes.get(key) != Some(value) {
                return false;
            }
        }
        
        true
    }
}

impl Default for TreeInspectorImpl {
    fn default() -> Self {
        Self::new()
    }
}