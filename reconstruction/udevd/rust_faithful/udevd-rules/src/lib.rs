pub mod parser;
pub mod matcher;
pub mod token;

use std::path::Path;

pub use matcher::RuleMatcher;
pub use parser::{parse_rules_file, Rule, RuleToken, DeviceProperties};
pub use token::{Operator, AssignmentOp};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ruleset {
    pub rules: Vec<Rule>,
}

impl Ruleset {
    pub fn new() -> Self {
        Self { rules: Vec::new() }
    }

    pub fn load_from_dir<P: AsRef<Path>>(dir: P) -> anyhow::Result<Self> {
        let mut ruleset = Self::new();
        let mut entries: Vec<_> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().map(|ext| ext == "rules").unwrap_or(false))
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let rules = parse_rules_file(&path)?;
            ruleset.rules.extend(rules);
        }
        Ok(ruleset)
    }

    pub fn add_rule(&mut self, rule: Rule) {
        self.rules.push(rule);
    }
}

impl Default for Ruleset {
    fn default() -> Self {
        Self::new()
    }
}