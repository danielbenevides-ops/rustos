use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;
use tokio::time::{interval, Duration};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorChip {
    pub name: String,
    pub adapter: String,
    pub sensors: Vec<Sensor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sensor {
    pub name: String,
    pub label: String,
    pub value: f64,
    pub unit: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub crit: Option<f64>,
    pub alarm: bool,
}

pub struct SensorsManager;

impl SensorsManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_sensors(&self) -> Result<Vec<SensorChip>> {
        let output = Command::new("sensors")
            .args(["-j"])
            .output()
            .context("Failed to run sensors -j")?;

        if !output.status.success() {
            anyhow::bail!("sensors -j failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let json: serde_json::Value = serde_json::from_str(&stdout)?;
        let mut chips = Vec::new();

        if let Some(obj) = json.as_object() {
            for (chip_name, chip_data) in obj {
                if let Some(chip_obj) = chip_data.as_object() {
                    let adapter = chip_obj.get("Adapter")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();

                    let mut sensors = Vec::new();
                    for (sensor_name, sensor_data) in chip_obj {
                        if sensor_name == "Adapter" { continue; }
                        if let Some(sensor_obj) = sensor_data.as_object() {
                            let mut sensor = Sensor {
                                name: sensor_name.to_string(),
                                label: sensor_name.to_string(),
                                value: 0.0,
                                unit: String::new(),
                                min: None,
                                max: None,
                                crit: None,
                                alarm: false,
                            };

                            if let Some(input) = sensor_obj.get("*_input").or_else(|| sensor_obj.get("input")) {
                                sensor.value = input.as_f64().unwrap_or(0.0);
                            }
                            
                            if let Some(label) = sensor_obj.get("label") {
                                sensor.label = label.as_str().unwrap_or("").to_string();
                            }
                            
                            if let Some(min) = sensor_obj.get("*_min").or_else(|| sensor_obj.get("min")) {
                                sensor.min = min.as_f64();
                            }
                            
                            if let Some(max) = sensor_obj.get("*_max").or_else(|| sensor_obj.get("max")) {
                                sensor.max = max.as_f64();
                            }
                            
                            if let Some(crit) = sensor_obj.get("*_crit").or_else(|| sensor_obj.get("crit")) {
                                sensor.crit = crit.as_f64();
                            }
                            
                            if let Some(alarm) = sensor_obj.get("*_alarm").or_else(|| sensor_obj.get("alarm")) {
                                sensor.alarm = alarm.as_f64().unwrap_or(0.0) != 0.0;
                            }

                            // Determine unit from sensor name
                            if sensor_name.contains("temp") {
                                sensor.unit = "°C".to_string();
                            } else if sensor_name.contains("fan") {
                                sensor.unit = "RPM".to_string();
                            } else if sensor_name.contains("in") || sensor_name.contains("volt") {
                                sensor.unit = "V".to_string();
                            } else if sensor_name.contains("power") {
                                sensor.unit = "W".to_string();
                            } else if sensor_name.contains("curr") {
                                sensor.unit = "A".to_string();
                            }

                            sensors.push(sensor);
                        }
                    }

                    chips.push(SensorChip {
                        name: chip_name.to_string(),
                        adapter,
                        sensors,
                    });
                }
            }
        }

        Ok(chips)
    }

    pub fn get_chip_sensors(&self, chip_name: &str) -> Result<Vec<Sensor>> {
        let chips = self.list_sensors()?;
        if let Some(chip) = chips.iter().find(|c| c.name == chip_name) {
            Ok(chip.sensors.clone())
        } else {
            anyhow::bail!("Chip '{}' not found", chip_name);
        }
    }

    pub async fn watch_sensors(&self) -> Result<()> {
        let mut interval = interval(Duration::from_secs(2));
        
        loop {
            interval.tick().await;
            
            // Clear screen
            print!("\x1B[2J\x1B[1;1H");
            
            let chips = self.list_sensors()?;
            for chip in chips {
                println!("{}:", chip.name);
                if !chip.adapter.is_empty() {
                    println!("  Adapter: {}", chip.adapter);
                }
                for sensor in chip.sensors {
                    let alarm = if sensor.alarm { " ALARM!" } else { "" };
                    println!("  {:<30} {:>8.2} {}", sensor.label, sensor.value, sensor.unit);
                    if let (Some(min), Some(max)) = (sensor.min, sensor.max) {
                        println!("     min: {:.2} max: {:.2}", min, max);
                    }
                    if let Some(crit) = sensor.crit {
                        println!("     crit: {:.2}", crit);
                    }
                    if alarm != "" {
                        println!("     {}", alarm);
                    }
                }
                println!();
            }
        }
    }
}

impl fmt::Display for SensorChip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ({} sensors)", self.name, self.sensors.len())
    }
}

impl fmt::Display for Sensor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let alarm = if self.alarm { " ALARM" } else { "" };
        write!(f, "  {:<30} {:>8.2} {}{}", self.label, self.value, self.unit, alarm)
    }
}

use std::fmt;