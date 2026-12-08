use std::path::Path;
use std::sync::Arc;
use udevd_rules::RuleMatcher;
use anyhow::Result;
use notify::{Watcher, RecommendedWatcher, RecursiveMode, Config};

pub struct RuleWatcher {
    _watcher: RecommendedWatcher,
}

impl RuleWatcher {
    pub fn new<P: AsRef<Path>>(path: P, matcher: Arc<RuleMatcher>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let matcher = matcher.clone();

        let mut watcher = RecommendedWatcher::new(
            move |res: Result<notify::Event, notify::Error>| {
                if let Ok(event) = res {
                    if event.kind.is_modify() || event.kind.is_create() || event.kind.is_remove() {
                        for path in event.paths {
                            if path.extension().map(|e| e == "rules").unwrap_or(false) {
                                if let Err(e) = matcher.reload(&path) {
                                    tracing::error!("Failed to reload rules from {:?}: {}", path, e);
                                } else {
                                    tracing::info!("Reloaded rules from {:?}", path);
                                }
                            }
                        }
                    }
                }
            },
            Config::default(),
        )?;

        watcher.watch(&path, RecursiveMode::Recursive)?;

        Ok(Self {
            _watcher: watcher,
        })
    }
}