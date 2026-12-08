use std::path::Path;
use std::sync::Arc;
use parking_lot::RwLock;
use ahash::AHashMap;
use crate::{Ruleset, Rule, RuleToken, DeviceProperties};

pub struct RuleMatcher {
    ruleset: Arc<RwLock<Ruleset>>,
    compiled_patterns: RwLock<AHashMap<String, regex::Regex>>,
}

impl RuleMatcher {
    pub fn new(ruleset: Ruleset) -> Self {
        Self {
            ruleset: Arc::new(RwLock::new(ruleset)),
            compiled_patterns: RwLock::new(AHashMap::new()),
        }
    }

    pub fn load_from_dir<P: AsRef<Path>>(dir: P) -> anyhow::Result<Self> {
        let ruleset = Ruleset::load_from_dir(dir)?;
        Ok(Self::new(ruleset))
    }

    pub fn reload(&self, dir: &Path) -> anyhow::Result<()> {
        let new_ruleset = Ruleset::load_from_dir(dir)?;
        *self.ruleset.write() = new_ruleset;
        self.compiled_patterns.write().clear();
        Ok(())
    }

    pub fn apply_rules(&self, device: &mut DeviceProperties) {
        let ruleset = self.ruleset.read();
        for rule in &ruleset.rules {
            if rule.matches(device) {
                rule.apply(device);
            }
        }
    }

    pub fn test_rules(&self, device: &DeviceProperties) -> Vec<Rule> {
        let ruleset = self.ruleset.read();
        ruleset.rules.iter().filter(|r| r.matches(device)).cloned().collect()
    }

    fn get_regex(&self, pattern: &str) -> anyhow::Result<regex::Regex> {
        let mut patterns = self.compiled_patterns.write();
        if let Some(re) = patterns.get(pattern) {
            return Ok(re.clone());
        }
        let re = regex::Regex::new(pattern)?;
        patterns.insert(pattern.to_string(), re.clone());
        Ok(re)
    }
}

impl Clone for RuleMatcher {
    fn clone(&self) -> Self {
        Self {
            ruleset: self.ruleset.clone(),
            compiled_patterns: RwLock::new(AHashMap::new()),
        }
    }
}