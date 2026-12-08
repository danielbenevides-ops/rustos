use std::sync::Arc;
use udevd_rules::{RuleMatcher, DeviceProperties as RulesDeviceProperties};
use crate::Device;

pub struct RulesEngine {
    pub matcher: Arc<RuleMatcher>,
}

impl RulesEngine {
    pub fn new(matcher: Arc<RuleMatcher>) -> Self {
        Self { matcher }
    }

    pub fn apply(&self, device: &mut Device) {
        let mut rules_props = Self::device_to_rules_props(&device.props);
        self.matcher.apply_rules(&mut rules_props);
        Self::apply_rules_props_to_device(&rules_props, &mut device.props);
    }

    pub fn test(&self, device: &Device) -> Vec<udevd_rules::Rule> {
        let rules_props = Self::device_to_rules_props(&device.props);
        self.matcher.test_rules(&rules_props)
    }

    fn device_to_rules_props(props: &crate::DeviceProperties) -> RulesDeviceProperties {
        let mut rules_props = RulesDeviceProperties::new();
        for (k, v) in &props.properties {
            rules_props.set(k.clone(), v.clone());
        }
        for tag in &props.tags {
            rules_props.add_tag(tag.clone());
        }
        for symlink in &props.symlinks {
            rules_props.add_symlink(symlink.clone());
        }
        rules_props
    }

    fn apply_rules_props_to_device(rules_props: &RulesDeviceProperties, device_props: &mut crate::DeviceProperties) {
        for (k, v) in &rules_props.properties {
            device_props.set(k.clone(), v.clone());
        }
        for tag in &rules_props.tags {
            device_props.add_tag(tag.clone());
        }
        for symlink in &rules_props.symlinks {
            device_props.add_symlink(symlink.clone());
        }
    }
}