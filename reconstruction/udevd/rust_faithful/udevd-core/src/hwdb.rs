use std::path::Path;
use std::collections::HashMap;
use anyhow::Result;
use crate::Device;

pub struct Hwdb {
    database: HashMap<String, HashMap<String, String>>,
}

impl Hwdb {
    pub fn new<P: AsRef<Path>>(hwdb_dir: P) -> Result<Self> {
        let mut database = HashMap::new();
        let hwdb_dir = hwdb_dir.as_ref();
        if hwdb_dir.exists() {
            for entry in walkdir::WalkDir::new(hwdb_dir) {
                let entry = entry?;
                if entry.path().extension().map(|e| e == "hwdb").unwrap_or(false) {
                    Self::parse_hwdb_file(entry.path(), &mut database)?;
                }
            }
        }
        Ok(Self { database })
    }

    fn parse_hwdb_file(path: &Path, database: &mut HashMap<String, HashMap<String, String>>) -> Result<()> {
        let content = std::fs::read_to_string(path)?;
        let mut current_key: Option<String> = None;
        let mut current_props: HashMap<String, String> = HashMap::new();

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with(' ') || line.starts_with('\t') {
                if let Some(key) = &current_key {
                    if let Some((prop_key, prop_value)) = line.trim().split_once('=') {
                        current_props.insert(prop_key.trim().to_string(), prop_value.trim().to_string());
                    }
                }
            } else {
                if let Some(key) = current_key.take() {
                    database.insert(key, current_props);
                }
                current_key = Some(line.to_string());
                current_props = HashMap::new();
            }
        }
        if let Some(key) = current_key {
            database.insert(key, current_props);
        }
        Ok(())
    }

    pub fn apply(&self, device: &mut Device) {
        let match_keys = self.generate_match_keys(device);
        for key in match_keys {
            if let Some(props) = self.database.get(&key) {
                for (k, v) in props {
                    device.props.set(k.clone(), v.clone());
                }
            }
        }
    }

    fn generate_match_keys(&self, device: &Device) -> Vec<String> {
        let mut keys = Vec::new();
        let props = &device.props;

        if let Some(devtype) = &props.devtype {
            keys.push(format!("{}:{}", props.subsystem, devtype));
        }
        keys.push(props.subsystem.clone());

        if let (Some(major), Some(minor)) = (props.major, props.minor) {
            keys.push(format!("b{}:{}", major, minor));
        }

        if let Some(id_vendor) = props.get("ID_VENDOR_ID") {
            if let Some(id_product) = props.get("ID_MODEL_ID") {
                keys.push(format!("usb:v{}p{}", id_vendor, id_product));
            }
        }

        if let Some(pci_id) = props.get("PCI_ID") {
            keys.push(format!("pci:{}", pci_id));
        }

        keys
    }

    pub fn query(&self, modalias: &str) -> Option<&HashMap<String, String>> {
        self.database.get(modalias)
    }
}