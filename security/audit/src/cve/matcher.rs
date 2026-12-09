use crate::common::types::*;
use crate::common::error::*;
use crate::cve::database::CveDatabase;
use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;

pub struct CveMatcher {
    database: Arc<CveDatabase>,
    // Mapping from check IDs to relevant CVE patterns
    check_cve_map: HashMap<String, Vec<String>>,
}

impl CveMatcher {
    pub fn new(database: Arc<CveDatabase>) -> Self {
        let mut matcher = Self {
            database,
            check_cve_map: HashMap::new(),
        };
        matcher.load_mappings();
        matcher
    }
    
    fn load_mappings(&mut self) {
        // Kernel hardening CVEs
        self.check_cve_map.insert("KH-001".to_string(), vec!["CVE-2014-5667".to_string(), "CVE-2015-1328".to_string()]);
        self.check_cve_map.insert("KH-002".to_string(), vec!["CVE-2017-5754".to_string(), "CVE-2018-3646".to_string()]);
        self.check_cve_map.insert("KH-003".to_string(), vec!["CVE-2019-18683".to_string(), "CVE-2020-14386".to_string()]);
        self.check_cve_map.insert("KH-004".to_string(), vec!["CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("KH-005".to_string(), vec!["CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("KH-006".to_string(), vec!["CVE-2019-18683".to_string()]);
        self.check_cve_map.insert("KH-007".to_string(), vec!["CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("KH-009".to_string(), vec!["CVE-2016-5343".to_string(), "CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("KH-010".to_string(), vec!["CVE-2017-1000371".to_string(), "CVE-2018-18710".to_string()]);
        self.check_cve_map.insert("KH-011".to_string(), vec!["CVE-2016-0728".to_string(), "CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("KH-013".to_string(), vec!["CVE-2014-3153".to_string(), "CVE-2015-3290".to_string()]);
        self.check_cve_map.insert("KH-014".to_string(), vec!["CVE-2015-3290".to_string()]);
        self.check_cve_map.insert("KH-016".to_string(), vec!["CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("KH-018".to_string(), vec!["CVE-2016-0728".to_string()]);
        self.check_cve_map.insert("KH-020".to_string(), vec!["CVE-2017-5754".to_string(), "CVE-2018-3646".to_string()]);
        
        // Userspace hardening CVEs
        self.check_cve_map.insert("UH-001".to_string(), vec!["CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("UH-002".to_string(), vec!["CVE-2016-10277".to_string(), "CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("UH-003".to_string(), vec!["CVE-2016-5343".to_string(), "CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("UH-004".to_string(), vec!["CVE-2017-1000371".to_string(), "CVE-2018-18710".to_string()]);
        self.check_cve_map.insert("UH-005".to_string(), vec!["CVE-2018-8897".to_string(), "CVE-2019-11135".to_string()]);
        self.check_cve_map.insert("UH-006".to_string(), vec!["CVE-2016-10277".to_string()]);
        self.check_cve_map.insert("UH-007".to_string(), vec!["CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("UH-008".to_string(), vec!["CVE-2017-5754".to_string(), "CVE-2018-3646".to_string()]);
        
        // Memory protection CVEs
        self.check_cve_map.insert("MP-001".to_string(), vec!["CVE-2017-1000371".to_string(), "CVE-2018-18710".to_string()]);
        self.check_cve_map.insert("MP-002".to_string(), vec!["CVE-2017-5754".to_string(), "CVE-2018-3646".to_string()]);
        self.check_cve_map.insert("MP-003".to_string(), vec!["CVE-2014-3153".to_string(), "CVE-2015-3290".to_string()]);
        self.check_cve_map.insert("MP-004".to_string(), vec!["CVE-2015-3290".to_string(), "CVE-2016-1585".to_string()]);
        self.check_cve_map.insert("MP-008".to_string(), vec!["CVE-2017-5754".to_string()]);
        self.check_cve_map.insert("MP-009".to_string(), vec!["CVE-2017-5753".to_string(), "CVE-2017-5715".to_string(), "CVE-2018-3639".to_string(), "CVE-2018-3646".to_string(), "CVE-2018-12130".to_string(), "CVE-2019-11135".to_string()]);
        
        // Network security CVEs
        self.check_cve_map.insert("NS-001".to_string(), vec!["CVE-2016-10277".to_string(), "CVE-2017-1000371".to_string()]);
        self.check_cve_map.insert("NS-005".to_string(), vec!["CVE-2016-10708".to_string(), "CVE-2018-15473".to_string(), "CVE-2019-6111".to_string()]);
        self.check_cve_map.insert("NS-006".to_string(), vec!["CVE-2014-0224".to_string(), "CVE-2015-0204".to_string(), "CVE-2016-2107".to_string()]);
        self.check_cve_map.insert("NS-011".to_string(), vec!["CVE-2012-6639".to_string(), "CVE-2016-5696".to_string()]);
        
        // Container security CVEs
        self.check_cve_map.insert("CS-001".to_string(), vec!["CVE-2019-5736".to_string(), "CVE-2019-14271".to_string()]);
        self.check_cve_map.insert("CS-002".to_string(), vec!["CVE-2019-5736".to_string()]);
        self.check_cve_map.insert("CS-005".to_string(), vec!["CVE-2016-10708".to_string()]);
        self.check_cve_map.insert("CS-007".to_string(), vec!["CVE-2019-5736".to_string(), "CVE-2019-14271".to_string(), "CVE-2020-15257".to_string()]);
        self.check_cve_map.insert("CS-008".to_string(), vec!["CVE-2019-5736".to_string()]);
        self.check_cve_map.insert("CS-010".to_string(), vec!["CVE-2019-5736".to_string()]);
        
        // Supply chain CVEs
        self.check_cve_map.insert("SC-001".to_string(), vec!["CVE-2018-1000877".to_string()]);
        self.check_cve_map.insert("SC-002".to_string(), vec!["CVE-2021-4104".to_string(), "CVE-2021-44228".to_string()]);
        self.check_cve_map.insert("SC-003".to_string(), vec!["CVE-2018-1000877".to_string(), "CVE-2020-10933".to_string()]);
        self.check_cve_map.insert("SC-004".to_string(), vec!["CVE-2018-1000877".to_string()]);
        self.check_cve_map.insert("SC-006".to_string(), vec!["CVE-2021-44228".to_string()]);
        self.check_cve_map.insert("SC-007".to_string(), vec!["CVE-2021-4104".to_string()]);
        self.check_cve_map.insert("SC-008".to_string(), vec!["CVE-2021-44228".to_string(), "CVE-2021-4104".to_string()]);
        self.check_cve_map.insert("SC-009".to_string(), vec!["CVE-2021-44228".to_string()]);
        self.check_cve_map.insert("SC-010".to_string(), vec!["CVE-2021-44228".to_string(), "CVE-2021-4104".to_string()]);
    }
    
    pub async fn match_finding(&self, finding: &Finding) -> Result<Vec<CveEntry>> {
        let mut cves = Vec::new();
        
        // First, check direct mappings
        if let Some(cve_ids) = self.check_cve_map.get(&finding.check_id) {
            for cve_id in cve_ids {
                if let Some(cve) = self.database.get(cve_id).await? {
                    cves.push(cve);
                }
            }
        }
        
        // Then, search by keywords from finding
        let keywords = self.extract_keywords(finding);
        for keyword in keywords {
            let results = self.database.search(&keyword).await?;
            for cve in results {
                if !cves.iter().any(|c| c.id == cve.id) {
                    cves.push(cve);
                }
            }
        }
        
        // Limit to top 10 most relevant
        cves.sort_by(|a, b| {
            let a_score = a.cvss_score.unwrap_or(0.0);
            let b_score = b.cvss_score.unwrap_or(0.0);
            b_score.partial_cmp(&a_score).unwrap()
        });
        cves.truncate(10);
        
        Ok(cves)
    }
    
    fn extract_keywords(&self, finding: &Finding) -> Vec<String> {
        let mut keywords: Vec<String> = Vec::new();
        
        // Add category-based keywords
        match finding.category {
            CheckCategory::KernelHardening => {
                keywords.extend(vec!["kernel".to_string(), "linux".to_string(), "hardening".to_string()]);
            }
            CheckCategory::UserspaceHardening => {
                keywords.extend(vec!["userspace".to_string(), "binary".to_string(), "hardening".to_string(), "pie".to_string(), "relro".to_string(), "fortify".to_string(), "stack protector".to_string()]);
            }
            CheckCategory::MemoryProtection => {
                keywords.extend(vec!["memory".to_string(), "aslr".to_string(), "selinux".to_string(), "apparmor".to_string(), "seccomp".to_string(), "landlock".to_string(), "kpti".to_string(), "spectre".to_string(), "meltdown".to_string()]);
            }
            CheckCategory::NetworkSecurity => {
                keywords.extend(vec!["network".to_string(), "firewall".to_string(), "ssh".to_string(), "tls".to_string(), "ssl".to_string(), "dns".to_string(), "wireguard".to_string()]);
            }
            CheckCategory::ContainerSecurity => {
                keywords.extend(vec!["container".to_string(), "docker".to_string(), "podman".to_string(), "kubernetes".to_string(), "crio".to_string(), "containerd".to_string()]);
            }
            CheckCategory::SupplyChain => {
                keywords.extend(vec!["supply chain".to_string(), "sbom".to_string(), "provenance".to_string(), "signature".to_string(), "dependency".to_string(), "build".to_string()]);
            }
            CheckCategory::Compliance => {
                keywords.extend(vec!["compliance".to_string(), "cis".to_string(), "stig".to_string()]);
            }
        }
        
        // Add keywords from title and description
        for word in finding.title.split_whitespace() {
            if word.len() > 3 {
                keywords.push(word.to_lowercase());
            }
        }
        
        // Add package names from evidence
        if let Some(evidence) = &finding.evidence {
            let packages = ["glibc", "openssl", "openssh", "systemd", "linux", "kernel", "docker", "containerd", "kubernetes", "runc"];
            for pkg in &packages {
                if evidence.to_lowercase().contains(pkg) {
                    keywords.push(pkg.to_string());
                }
            }
        }
        
        keywords.dedup();
        keywords
    }
}