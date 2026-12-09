use crate::common::types::*;
use crate::common::config::*;
use crate::common::error::*;
use crate::scanner::Scanner;
use crate::output::OutputGenerator;
use crate::remediation::RemediationEngine;
use crate::cve::CveManager;
use crate::compliance::{ComplianceManager, ComplianceReporter};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use tracing::{info, warn, error, Level};
use tracing_subscriber::FmtSubscriber;

#[derive(Parser)]
#[command(name = "rustos-audit")]
#[command(about = "Comprehensive security audit framework for RustOS")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    
    #[arg(short, long, global = true, help = "Configuration file path")]
    config: Option<PathBuf>,
    
    #[arg(short, long, global = true, help = "Output directory")]
    output_dir: Option<PathBuf>,
    
    #[arg(short, long, global = true, help = "Output formats")]
    format: Vec<OutputFormatCli>,
    
    #[arg(long, global = true, help = "Enable parallel execution")]
    parallel: bool,
    
    #[arg(long, global = true, help = "Severity threshold")]
    severity: Option<SeverityCli>,
    
    #[arg(long, global = true, help = "Categories to run")]
    category: Vec<CheckCategoryCli>,
    
    #[arg(long, global = true, help = "Skip specific checks")]
    skip: Vec<String>,
    
    #[arg(long, global = true, help = "Only run specific checks")]
    only: Vec<String>,
    
    #[arg(long, global = true, help = "Compliance frameworks")]
    compliance: Vec<ComplianceFrameworkCli>,
    
    #[arg(long, global = true, help = "CVE database path")]
    cve_db: Option<PathBuf>,
    
    #[arg(long, global = true, help = "Timeout in seconds")]
    timeout: Option<u64>,
    
    #[arg(short, long, global = true, help = "Verbose output")]
    verbose: bool,
    
    #[arg(long, global = true, help = "Quiet output")]
    quiet: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Run security audit
    Run,
    /// Update CVE database
    UpdateCve,
    /// Generate compliance report
    Compliance {
        #[arg(help = "Compliance framework")]
        framework: ComplianceFrameworkCli,
    },
    /// List available checks
    ListChecks {
        #[arg(long, help = "Show checks by category")]
        by_category: bool,
    },
    /// Show configuration
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Show version
    Version,
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Show current configuration
    Show,
    /// Generate default configuration
    Generate {
        #[arg(short, long, help = "Output path")]
        output: Option<PathBuf>,
    },
}

#[derive(Clone, ValueEnum)]
enum OutputFormatCli {
    Json,
    Markdown,
    Html,
    Csv,
    Sarif,
    Junit,
}

#[derive(Clone, ValueEnum)]
enum SeverityCli {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

#[derive(Clone, ValueEnum)]
enum CheckCategoryCli {
    KernelHardening,
    UserspaceHardening,
    MemoryProtection,
    NetworkSecurity,
    ContainerSecurity,
    SupplyChain,
    Compliance,
}

#[derive(Clone, ValueEnum)]
enum ComplianceFrameworkCli {
    Cis,
    Stig,
    Nist800_53,
    Iso27001,
    PciDss,
    Hipaa,
    Gdpr,
}

impl From<OutputFormatCli> for OutputFormat {
    fn from(f: OutputFormatCli) -> Self {
        match f {
            OutputFormatCli::Json => OutputFormat::Json,
            OutputFormatCli::Markdown => OutputFormat::Markdown,
            OutputFormatCli::Html => OutputFormat::Html,
            OutputFormatCli::Csv => OutputFormat::Csv,
            OutputFormatCli::Sarif => OutputFormat::Sarif,
            OutputFormatCli::Junit => OutputFormat::Junit,
        }
    }
}

impl From<SeverityCli> for Severity {
    fn from(s: SeverityCli) -> Self {
        match s {
            SeverityCli::Critical => Severity::Critical,
            SeverityCli::High => Severity::High,
            SeverityCli::Medium => Severity::Medium,
            SeverityCli::Low => Severity::Low,
            SeverityCli::Info => Severity::Info,
        }
    }
}

impl From<CheckCategoryCli> for CheckCategory {
    fn from(c: CheckCategoryCli) -> Self {
        match c {
            CheckCategoryCli::KernelHardening => CheckCategory::KernelHardening,
            CheckCategoryCli::UserspaceHardening => CheckCategory::UserspaceHardening,
            CheckCategoryCli::MemoryProtection => CheckCategory::MemoryProtection,
            CheckCategoryCli::NetworkSecurity => CheckCategory::NetworkSecurity,
            CheckCategoryCli::ContainerSecurity => CheckCategory::ContainerSecurity,
            CheckCategoryCli::SupplyChain => CheckCategory::SupplyChain,
            CheckCategoryCli::Compliance => CheckCategory::Compliance,
        }
    }
}

impl From<ComplianceFrameworkCli> for ComplianceFramework {
    fn from(c: ComplianceFrameworkCli) -> Self {
        match c {
            ComplianceFrameworkCli::Cis => ComplianceFramework::Cis,
            ComplianceFrameworkCli::Stig => ComplianceFramework::Stig,
            ComplianceFrameworkCli::Nist800_53 => ComplianceFramework::Nist800_53,
            ComplianceFrameworkCli::Iso27001 => ComplianceFramework::Iso27001,
            ComplianceFrameworkCli::PciDss => ComplianceFramework::PciDss,
            ComplianceFrameworkCli::Hipaa => ComplianceFramework::Hipaa,
            ComplianceFrameworkCli::Gdpr => ComplianceFramework::Gdpr,
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    
    // Initialize logging
    let level = if cli.verbose {
        Level::DEBUG
    } else if cli.quiet {
        Level::WARN
    } else {
        Level::INFO
    };
    
    let subscriber = FmtSubscriber::builder()
        .with_max_level(level)
        .with_target(false)
        .with_thread_ids(false)
        .with_thread_names(false)
        .finish();
    
    tracing::subscriber::set_global_default(subscriber)
        .expect("Failed to set tracing subscriber");
    
    // Load configuration
    let mut config = if let Some(config_path) = cli.config {
        AuditConfig::from_file(&config_path)?
    } else {
        AuditConfig::default()
    };
    
    // Override with CLI arguments
    if let Some(output_dir) = cli.output_dir {
        config.output_dir = output_dir.to_string_lossy().to_string();
    }
    
    if !cli.format.is_empty() {
        config.output_formats = cli.format.into_iter().map(Into::into).collect();
    }
    
    config.parallel = cli.parallel;
    
    if let Some(severity) = cli.severity {
        config.severity_threshold = severity.into();
    }
    
    if !cli.category.is_empty() {
        config.categories = cli.category.into_iter().map(Into::into).collect();
    }
    
    config.skip_checks = cli.skip;
    config.only_checks = cli.only;
    
    if !cli.compliance.is_empty() {
        config.compliance_frameworks = cli.compliance.into_iter().map(Into::into).collect();
    }
    
    if let Some(cve_db) = cli.cve_db {
        config.cve_db_path = Some(cve_db.to_string_lossy().to_string());
    }
    
    if let Some(timeout) = cli.timeout {
        config.timeout_secs = timeout;
    }
    
    // Execute command
    match cli.command {
        Commands::Run => run_audit(config).await,
        Commands::UpdateCve => update_cve_database(config).await,
        Commands::Compliance { framework } => generate_compliance_report(config, framework.into()).await,
        Commands::ListChecks { by_category } => list_checks(by_category).await,
        Commands::Config { action } => handle_config(action).await,
        Commands::Version => {
            println!("rustos-audit {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    }
}

async fn run_audit(config: AuditConfig) -> Result<()> {
    info!("Starting security audit");
    
    // Initialize CVE manager
    let cve_manager = CveManager::new(&config).await?;
    
    // Create scanner
    let scanner = Scanner::new(config.clone()).with_cve_db(cve_manager.database.clone());
    
    // Run audit
    let mut report = scanner.run().await?;
    
    // Enrich with CVE data
    if let Err(e) = cve_manager.enrich_findings(&mut report.findings).await {
        warn!("Failed to enrich findings with CVE data: {}", e);
    }
    
    // Apply remediations
    let remediation_engine = RemediationEngine::new();
    for finding in &mut report.findings {
        remediation_engine.apply_remediation(finding);
    }
    
    // Generate compliance reports
    let compliance_manager = ComplianceManager::new();
    let compliance_reports = compliance_manager.generate_all_reports(&report.findings).await?;
    report.compliance = compliance_reports.iter()
        .map(|(fw, r)| (*fw, r.summary.clone()))
        .collect();
    
    // Generate output
    let output_generator = OutputGenerator::new(&config.output_dir, config.output_formats.clone());
    output_generator.generate(&report)?;
    
    // Generate compliance reports
    let compliance_reporter = ComplianceReporter::new(&config.output_dir);
    compliance_reporter.generate_all(&compliance_reports)?;
    
    // Print summary
    print_summary(&report);
    
    // Exit with error code if critical/high findings
    if report.summary.critical_findings > 0 || report.summary.high_findings > 0 {
        std::process::exit(1);
    }
    
    Ok(())
}

async fn update_cve_database(config: AuditConfig) -> Result<()> {
    info!("Updating CVE database");
    
    let mut cve_manager = CveManager::new(&config).await?;
    cve_manager.update().await?;
    
    let stats = cve_manager.database.stats();
    info!("CVE database updated: {} entries", stats.total_entries);
    
    for (severity, count) in stats.by_severity {
        info!("  {:?}: {}", severity, count);
    }
    
    Ok(())
}

async fn generate_compliance_report(config: AuditConfig, framework: ComplianceFramework) -> Result<()> {
    info!("Generating compliance report for {:?}", framework);
    
    // Run audit first
    let scanner = Scanner::new(config.clone());
    let report = scanner.run().await?;
    
    // Generate compliance report
    let compliance_manager = ComplianceManager::new();
    let compliance_report = compliance_manager.generate_report(framework, &report.findings).await?;
    
    // Output
    let compliance_reporter = ComplianceReporter::new(&config.output_dir);
    let mut reports = std::collections::HashMap::new();
    reports.insert(framework, compliance_report);
    compliance_reporter.generate_all(&reports)?;
    
    info!("Compliance report generated in {}", config.output_dir);
    Ok(())
}

async fn list_checks(by_category: bool) -> Result<()> {
    let mut checks = Vec::new();
    crate::checks::register_all_checks(&mut checks);
    
    if by_category {
        let mut by_cat: std::collections::HashMap<CheckCategory, Vec<&crate::common::types::Check>> = std::collections::HashMap::new();
        for check in &checks {
            by_cat.entry(check.category).or_default().push(check);
        }
        
        for (category, checks) in by_cat {
            println!("\n=== {:?} ({}) ===", category, checks.len());
            for check in checks {
                println!("  {} - {} [{:?}]", check.id, check.name, check.severity);
            }
        }
    } else {
        for check in &checks {
            println!("{} - {} [{:?}] {:?}", check.id, check.name, check.category, check.severity);
        }
    }
    
    println!("\nTotal checks: {}", checks.len());
    Ok(())
}

async fn handle_config(action: ConfigAction) -> Result<()> {
    match action {
        ConfigAction::Show => {
            let config = AuditConfig::default();
            println!("{}", toml::to_string_pretty(&config)?);
        }
        ConfigAction::Generate { output } => {
            let config = AuditConfig::default();
            let path = output.unwrap_or_else(|| PathBuf::from("audit-config.toml"));
            config.save(&path)?;
            println!("Configuration saved to {}", path.display());
        }
    }
    Ok(())
}

fn print_summary(report: &AuditReport) {
    println!("\n{}", "=".repeat(60));
    println!("SECURITY AUDIT SUMMARY");
    println!("{}", "=".repeat(60));
    println!("Hostname: {}", report.hostname);
    println!("Duration: {} ms", report.duration_ms);
    println!();
    println!("Checks: {} total, {} passed, {} failed, {} warnings",
        report.summary.total_checks,
        report.summary.passed,
        report.summary.failed,
        report.summary.warnings);
    println!();
    println!("Findings by severity:");
    println!("  Critical: {}", report.summary.critical_findings);
    println!("  High:     {}", report.summary.high_findings);
    println!("  Medium:   {}", report.summary.medium_findings);
    println!("  Low:      {}", report.summary.low_findings);
    println!("  Info:     {}", report.summary.info_findings);
    println!();
    
    if !report.compliance.is_empty() {
        println!("Compliance:");
        for (framework, summary) in &report.compliance {
            println!("  {:?}: {:.1}% ({}/{})",
                framework, summary.score, summary.passed, summary.total_controls);
        }
    }
    
    println!("\nReports saved to: {}", std::env::current_dir().unwrap().join(&report.id).display());
}