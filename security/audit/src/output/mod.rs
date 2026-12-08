pub mod json;
pub mod markdown;
pub mod html;
pub mod csv;
pub mod sarif;
pub mod junit;

use crate::common::types::*;
use crate::common::error::*;
use anyhow::Result;
use std::fs;
use std::path::Path;

pub struct OutputGenerator {
    output_dir: String,
    formats: Vec<OutputFormat>,
}

impl OutputGenerator {
    pub fn new(output_dir: &str, formats: Vec<OutputFormat>) -> Self {
        Self {
            output_dir: output_dir.to_string(),
            formats,
        }
    }
    
    pub fn generate(&self, report: &AuditReport) -> Result<()> {
        fs::create_dir_all(&self.output_dir)?;
        
        let timestamp = report.completed_at.format("%Y%m%d_%H%M%S");
        let base_name = format!("audit_{}_{}", report.hostname, timestamp);
        
        for format in &self.formats {
            let filename = match format {
                OutputFormat::Json => format!("{}/{}.json", self.output_dir, base_name),
                OutputFormat::Markdown => format!("{}/{}.md", self.output_dir, base_name),
                OutputFormat::Html => format!("{}/{}.html", self.output_dir, base_name),
                OutputFormat::Csv => format!("{}/{}.csv", self.output_dir, base_name),
                OutputFormat::Sarif => format!("{}/{}.sarif", self.output_dir, base_name),
                OutputFormat::Junit => format!("{}/{}.xml", self.output_dir, base_name),
            };
            
            match format {
                OutputFormat::Json => self.write_json(&filename, report)?,
                OutputFormat::Markdown => self.write_markdown(&filename, report)?,
                OutputFormat::Html => self.write_html(&filename, report)?,
                OutputFormat::Csv => self.write_csv(&filename, report)?,
                OutputFormat::Sarif => self.write_sarif(&filename, report)?,
                OutputFormat::Junit => self.write_junit(&filename, report)?,
            }
        }
        
        // Also write a latest symlink/copy
        let latest_json = format!("{}/audit_latest.json", self.output_dir);
        self.write_json(&latest_json, report)?;
        
        Ok(())
    }
    
    fn write_json(&self, path: &str, report: &AuditReport) -> Result<()> {
        let json = serde_json::to_string_pretty(report)?;
        fs::write(path, json)?;
        Ok(())
    }
    
    fn write_markdown(&self, path: &str, report: &AuditReport) -> Result<()> {
        let md = markdown::generate(report)?;
        fs::write(path, md)?;
        Ok(())
    }
    
    fn write_html(&self, path: &str, report: &AuditReport) -> Result<()> {
        let html = html::generate(report)?;
        fs::write(path, html)?;
        Ok(())
    }
    
    fn write_csv(&self, path: &str, report: &AuditReport) -> Result<()> {
        let csv = csv::generate(report)?;
        fs::write(path, csv)?;
        Ok(())
    }
    
    fn write_sarif(&self, path: &str, report: &AuditReport) -> Result<()> {
        let sarif = sarif::generate(report)?;
        fs::write(path, sarif)?;
        Ok(())
    }
    
    fn write_junit(&self, path: &str, report: &AuditReport) -> Result<()> {
        let junit = junit::generate(report)?;
        fs::write(path, junit)?;
        Ok(())
    }
}