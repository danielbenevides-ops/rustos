pub mod device;
pub mod netlink;
pub mod hwdb;
pub mod builtin;
pub mod rules;
pub mod watch;

use std::path::Path;
use std::sync::Arc;
use anyhow::Result;
use udevd_rules::{Ruleset, RuleMatcher};

pub use device::{Device, DeviceDb, DeviceProperties};
pub use netlink::{NetlinkListener, Uevent};
pub use hwdb::Hwdb;
pub use builtin::{BuiltinCommand, BuiltinRegistry};
pub use rules::RulesEngine;
pub use watch::RuleWatcher;

pub struct UdevContext {
    pub device_db: Arc<DeviceDb>,
    pub rules_engine: RulesEngine,
    pub hwdb: Hwdb,
    pub builtin_registry: BuiltinRegistry,
    pub rule_watcher: Option<RuleWatcher>,
}

impl UdevContext {
    pub fn new<P: AsRef<Path>>(rules_dir: P, hwdb_dir: P) -> Result<Self> {
        let device_db = Arc::new(DeviceDb::new());
        let ruleset = Ruleset::load_from_dir(&rules_dir)?;
        let rule_matcher = RuleMatcher::new(ruleset);
        let rules_engine = RulesEngine::new(Arc::new(rule_matcher));
        let hwdb = Hwdb::new(hwdb_dir)?;
        let builtin_registry = BuiltinRegistry::new();

        Ok(Self {
            device_db,
            rules_engine,
            hwdb,
            builtin_registry,
            rule_watcher: None,
        })
    }

    pub fn start_rule_watcher<P: AsRef<Path>>(&mut self, rules_dir: P) -> Result<()> {
        let watcher = RuleWatcher::new(rules_dir, self.rules_engine.matcher.clone())?;
        self.rule_watcher = Some(watcher);
        Ok(())
    }

    pub fn process_uevent(&mut self, uevent: Uevent) -> Result<()> {
        let mut device = Device::from_uevent(uevent)?;
        self.hwdb.apply(&mut device);
        self.rules_engine.apply(&mut device);
        self.device_db.add_device(device);
        Ok(())
    }
}