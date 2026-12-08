//! Main entry point for rustos-security-audit

use rustos_security_audit::{
    common::{AuditContext, OutputFormat, Severity},
    scanner::SecurityScanner,
    compliance::ComplianceReporter,
    cve::{CVEDatabase, CVEReportGenerator},
    remediation::RemediationDatabase,
};
use clap::{Parser, Subcommand};
use anyhow::Result;
use std::path::PathBuf;
use tracing_subscriber::{EnvFilter, fmt::format::FmtSpan};

#[derive(Parser)]
#[command(name = "rustos-audit")]
#[command(about = "RustOS Security Audit Framework", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    
    /// Output format
    #[arg(short, long, default_value = "markdown", value_enum)]
    format: OutputFormat,
    
    /// Output file path
    #[arg(short, long)]
    output: Option<PathBuf>,
    
    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
    
    /// Fail on severity threshold
    #[arg(long, value_enum)]
    fail_on: Option<Severity>,
    
    /// Configuration file
    #[arg(short, long)]
    config: Option<PathBuf>,
    
    /// Categories to scan (comma-separated)
    #[arg(long)]
    categories: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run full security audit
    Scan,
    
    /// Run specific category checks
    Category {
        /// Category to scan
        name: String,
    },
    
    /// Generate compliance report
    Compliance {
        /// Compliance framework
        #[arg(value_enum)]
        framework: ComplianceFramework,
    },
    
    /// Generate CVE report
    Cve,
    
    /// Show remediation for findings
    Remediate {
        /// Check ID to show remediation for
        check_id: Option<String>,
    },
    
    /// Sync CVE database
    CveSync,
    
    /// List available checks
    ListChecks,
    
    /// Show version info
    Version,
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum ComplianceFramework {
    Cis,
    Stig,
    Nist,
    PciDss,
    Iso27001,
    Soc2,
    Gdpr,
    Hipaa,
}

impl From<ComplianceFramework> for rustos_security_audit::common::ComplianceFramework {
    fn from(f: ComplianceFramework) -> Self {
        match f {
            ComplianceFramework::Cis => rustos_security_audit::common::ComplianceFramework::CIS,
            ComplianceFramework::Stig => rustos_security_audit::common::ComplianceFramework::STIG,
            ComplianceFramework::Nist => rustos_security_audit::common::ComplianceFramework::NIST,
            ComplianceFramework::PciDss => rustos_security_audit::common::ComplianceFramework::PCI_DSS,
            ComplianceFramework::Iso27001 => rustos_security_audit::common::ComplianceFramework::ISO27001,
            ComplianceFramework::Soc2 => rustos_security_audit::common::ComplianceFramework::SOC2,
            ComplianceFramework::Gdpr => rustos_security_audit::common::ComplianceFramework::GDPR,
            ComplianceFramework::Hipaa => rustos_security_audit::common::ComplianceFramework::HIPAA,
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    
    // Initialize tracing
    let filter = if cli.verbose {
        EnvFilter::new("debug")
    } else {
        EnvFilter::new("info")
    };
    
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_span_events(FmtSpan::CLOSE)
        .init();
    
    match cli.command {
        Commands::Scan => run_scan(cli).await?,
        Commands::Category { name } => run_category(cli, name).await?,
        Commands::Compliance { framework } => run_compliance(cli, framework.into()).await?,
        Commands::Cve => run_cve_report(cli).await?,
        Commands::Remediate { check_id } => run_remediate(cli, check_id).await?,
        Commands::CveSync => run_cve_sync().await?,
        Commands::ListChecks => list_checks().await?,
        Commands::Version => show_version(),
    }
    
    Ok(())
}

async fn run_scan(cli: Cli) -> Result<()> {
    let context = AuditContext::default();
    let mut scanner = SecurityScanner::new(context, cli.format, cli.output.as_ref().map(|p| p.display().to_string()))
        .with_verbose(cli.verbose)
        .with_fail_on_severity(cli.fail_on);
    
    let report = scanner.run().await?;
    
    if cli.verbose {
        println!("Audit completed successfully");
        println!("Risk Score: {:.1}/100", report.summary.risk_score);
    }
    
    // Check if we should exit with error code
    if let Some(threshold) = cli.fail_on {
        let max_severity = report.findings.iter()
            .map(|f| f.severity)
            .max()
            .unwrap_or(rustos_security_audit::common::Severity::Info);
        if max_severity >= threshold {
            std::process::exit(1);
        }
    }
    
    Ok(())
}

async fn run_category(cli: Cli, name: String) -> Result<()> {
    let context = AuditContext::default();
    let mut scanner = SecurityScanner::new(context, cli.format, cli.output.as_ref().map(|p| p.display().to_string()))
        .with_verbose(cli.verbose);
    
    // Gather context first
    scanner.gather_context().await?;
    
    let findings = scanner.engine.run_category(&name).await?;
    
    // Create a minimal report for output
    let summary = scanner.generate_summary(&findings);
    let report = rustos_security_audit::common::AuditReport {
        audit_id: scanner.engine.context.audit_id,
        timestamp: scanner.engine.context.timestamp,
        context: scanner.engine.context.clone(),
        findings,
        summary,
        metadata: rustos_security_audit::common::ReportMetadata {
            version: env!("CARGO_PKG_VERSION").to_string(),
            generator: "rustos-security-audit".to_string(),
            scan_duration_ms: 0,
            scanned_by: std::env::var("USER").unwrap_or_else(|_| "unknown".to_string()),
        },
    };
    
    scanner.output_report(&report).await?;
    
    Ok(())
}

async fn run_compliance(cli: Cli, framework: rustos_security_audit::common::ComplianceFramework) -> Result<()> {
    let context = AuditContext::default();
    let mut scanner = SecurityScanner::new(context, cli.format, cli.output.as_ref().map(|p| p.display().to_string()))
        .with_verbose(cli.verbose);
    
    scanner.gather_context().await?;
    let findings = scanner.engine.run_all().await?;
    
    let reporter = ComplianceReporter::new();
    let output = reporter.generate_report(&findings, framework, cli.format)?;
    
    if let Some(path) = cli.output {
        std::fs::write(path, output)?;
    } else {
        println!("{}", output);
    }
    
    Ok(())
}

async fn run_cve_report(cli: Cli) -> Result<()> {
    let context = AuditContext::default();
    let mut scanner = SecurityScanner::new(context, cli.format, cli.output.as_ref().map(|p| p.display().to_string()))
        .with_verbose(cli.verbose);
    
    scanner.gather_context().await?;
    let findings = scanner.engine.run_all().await?;
    
    let mut cve_db = CVEDatabase::new();
    cve_db.load_local()?;
    
    let mut generator = CVEReportGenerator::new(cve_db);
    let output = generator.generate_report(&findings, cli.format)?;
    
    if let Some(path) = cli.output {
        std::fs::write(path, output)?;
    } else {
        println!("{}", output);
    }
    
    Ok(())
}

async fn run_remediate(cli: Cli, check_id: Option<String>) -> Result<()> {
    let db = RemediationDatabase::new();
    
    if let Some(id) = check_id {
        if let Some(remediation) = db.get_remediation(&id) {
            print_remediation(&id, &remediation);
        } else {
            eprintln!("No remediation found for check: {}", id);
            std::process::exit(1);
        }
    } else {
        // Print all remediations
        for (id, remediation) in db.get_all() {
            print_remediation(id, remediation);
        }
    }
    
    Ok(())
}

fn print_remediation(id: &str, remediation: &rustos_security_audit::common::Remediation) {
    println!("\n=== {} ===", id);
    println!("Summary: {}", remediation.summary);
    println!("Effort: {:?}", remediation.effort);
    println!("Risk: {:?}", remediation.risk);
    println!("Automatable: {}", remediation.automatable);
    
    if !remediation.references.is_empty() {
        println!("References:");
        for ref_ in &remediation.references {
            println!("  - {}", ref_);
        }
    }
    
    println!("Steps:");
    for step in &remediation.steps {
        println!("  {}. {}", step.order, step.description);
        if let Some(cmd) = &step.command {
            println!("     Command: {}", cmd);
        }
        if let Some(config) = &step.config_change {
            println!("     Config: {} {} = {} ({:?})", config.file, config.key, config.value, config.action);
        }
        if let Some(verify) = &step.verification {
            println!("     Verify: {}", verify);
        }
    }
    
    if let Some(script) = &remediation.script {
        println!("Automation Script:");
        println!("{}", script);
    }
}

async fn run_cve_sync() -> Result<()> {
    let mut cve_db = CVEDatabase::new();
    cve_db.update()?;
    println!("CVE database updated successfully");
    Ok(())
}

async fn list_checks() -> Result<()> {
    let context = AuditContext::default();
    let scanner = SecurityScanner::new(context, OutputFormat::Json, None);
    
    println!("Available Checks:");
    println!("=================");
    
    // This would need access to the engine's checks
    // For now, print categories
    println!("Categories:");
    println!("  kernel");
    println!("  userspace");
    println!("  memory");
    println!("  network");
    println!("  container");
    println!("  supply-chain");
    
    Ok(())
}

fn show_version() {
    println!("rustos-security-audit {}", env!("CARGO_PKG_VERSION"));
    println!("RustOS Security Audit Framework");
}