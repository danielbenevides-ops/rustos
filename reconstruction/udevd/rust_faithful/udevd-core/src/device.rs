use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use crate::Uevent;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceProperties {
    pub syspath: String,
    pub devpath: String,
    pub subsystem: String,
    pub devtype: Option<String>,
    pub action: String,
    pub seqnum: u64,
    pub major: Option<u32>,
    pub minor: Option<u32>,
    pub devname: Option<String>,
    pub properties: HashMap<String, String>,
    pub tags: Vec<String>,
    pub symlinks: Vec<String>,
}

impl DeviceProperties {
    pub fn new() -> Self {
        Self {
            syspath: String::new(),
            devpath: String::new(),
            subsystem: String::new(),
            devtype: None,
            action: String::new(),
            seqnum: 0,
            major: None,
            minor: None,
            devname: None,
            properties: HashMap::new(),
            tags: Vec::new(),
            symlinks: Vec::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.properties.get(key).map(|s| s.as_str())
    }

    pub fn set(&mut self, key: String, value: String) {
        self.properties.insert(key, value);
    }

    pub fn append(&mut self, key: String, value: String) {
        let entry = self.properties.entry(key).or_default();
        if !entry.is_empty() {
            entry.push(' ');
        }
        entry.push_str(&value);
    }

    pub fn has(&self, key: &str) -> bool {
        self.properties.contains_key(key)
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    pub fn add_symlink(&mut self, symlink: String) {
        if !self.symlinks.contains(&symlink) {
            self.symlinks.push(symlink);
        }
    }

    pub fn devnode_path(&self) -> Option<PathBuf> {
        self.devname.as_ref().map(|n| PathBuf::from("/dev").join(n))
    }
}

impl Default for DeviceProperties {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub props: DeviceProperties,
    pub is_initialized: bool,
    pub db_persisted: bool,
}

impl Device {
    pub fn from_uevent(uevent: Uevent) -> anyhow::Result<Self> {
        let mut props = DeviceProperties::new();
        props.syspath = uevent.syspath;
        props.devpath = uevent.devpath;
        props.subsystem = uevent.subsystem;
        props.devtype = uevent.devtype;
        props.action = uevent.action;
        props.seqnum = uevent.seqnum;
        props.major = uevent.major;
        props.minor = uevent.minor;

        for (k, v) in uevent.properties {
            props.set(k, v);
        }

        if let (Some(major), Some(minor)) = (props.major, props.minor) {
            props.devname = Some(format!("char/{}:{}", major, minor));
        }

        Ok(Self {
            props,
            is_initialized: false,
            db_persisted: false,
        })
    }

    pub fn devnode(&self) -> Option<PathBuf> {
        self.props.devnode_path()
    }

    pub fn syspath(&self) -> &str {
        &self.props.syspath
    }

    pub fn subsystem(&self) -> &str {
        &self.props.subsystem
    }

    pub fn action(&self) -> &str {
        &self.props.action
    }
}

#[derive(Debug, Default)]
pub struct DeviceDb {
    devices: RwLock<HashMap<String, Arc<Device>>>,
    by_syspath: RwLock<HashMap<String, String>>,
    by_devname: RwLock<HashMap<String, String>>,
    seqnum: RwLock<u64>,
}

impl DeviceDb {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_device(&self, device: Device) -> Arc<Device> {
        let device = Arc::new(device);
        let devpath = device.props.devpath.clone();
        let syspath = device.props.syspath.clone();
        let devname = device.props.devname.clone();

        self.devices.write().insert(devpath.clone(), device.clone());
        self.by_syspath.write().insert(syspath, devpath.clone());
        if let Some(dn) = devname {
            self.by_devname.write().insert(dn, devpath);
        }
        device
    }

    pub fn get_by_devpath(&self, devpath: &str) -> Option<Arc<Device>> {
        self.devices.read().get(devpath).cloned()
    }

    pub fn get_by_syspath(&self, syspath: &str) -> Option<Arc<Device>> {
        let devpath = self.by_syspath.read().get(syspath).cloned()?;
        self.devices.read().get(&devpath).cloned()
    }

    pub fn get_by_devname(&self, devname: &str) -> Option<Arc<Device>> {
        let devpath = self.by_devname.read().get(devname).cloned()?;
        self.devices.read().get(&devpath).cloned()
    }

    pub fn remove_device(&self, devpath: &str) -> Option<Arc<Device>> {
        if let Some(device) = self.devices.write().remove(devpath) {
            self.by_syspath.write().remove(&device.props.syspath);
            if let Some(dn) = &device.props.devname {
                self.by_devname.write().remove(dn);
            }
            Some(device)
        } else {
            None
        }
    }

    pub fn next_seqnum(&self) -> u64 {
        let mut seq = self.seqnum.write();
        *seq += 1;
        *seq
    }

    pub fn persist(&self, run_dir: &Path) -> anyhow::Result<()> {
        let db_path = run_dir.join("udev").join("devices.db");
        std::fs::create_dir_all(db_path.parent().unwrap())?;
        let devices: Vec<Device> = self.devices.read().values().map(|d| (*d).as_ref().clone()).collect();
        let data = serde_json::to_vec(&devices)?;
        std::fs::write(db_path, data)?;
        Ok(())
    }

    pub fn load(run_dir: &Path) -> anyhow::Result<Self> {
        let db_path = run_dir.join("udev").join("devices.db");
        if !db_path.exists() {
            return Ok(Self::new());
        }
        let data = std::fs::read(db_path)?;
        let devices: Vec<Device> = serde_json::from_slice(&data)?;
        let db = Self::new();
        for device in devices {
            db.add_device(device);
        }
        Ok(db)
    }
}