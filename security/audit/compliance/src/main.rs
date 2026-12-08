//! Compliance reporting binary

use rustos_security_audit::{
    common::{AuditContext, OutputFormat},
    scanner::SecurityScanner,
    compliance::ComplianceReporter,
};
use clap::{Parser, ValueEnum};
use anyhow::Result;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "rustos-compliance")]
#[command(about = "Compliance Reporting Tool")]
struct Cli {
    /// Compliance framework
    #[arg(value_enum, default_value = "cis")]
    framework: Framework,
    
    /// Output format
    #[arg(short, long, default_value = "markdown")]
    format: OutputFormat,
    
    /// Output file
    #[arg(short, long)]
    output: Option<PathBuf>,
    
    /// Run full audit first
    #[arg(long)]
    scan: bool,
    
    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
    
    /// Fail on compliance score below threshold
    #[arg(long)]
    fail_below: Option<f64>,
}

#[derive(ValueEnum, Clone, Copy)]
enum Framework {
    Cis,
    Stig,
    Nist,
    PciDss,
    Iso27001,
    Soc2,
    Gdpr,
    Hipaa,
}

impl From<Framework> for rustos_security_audit::common::ComplianceFramework {
    fn from(f: Framework) -> Self {
        match f {
            Framework::Cis => rustos_security_audit::common::ComplianceFramework::CIS,
            Framework::Stig => rustos_security_audit::common::ComplianceFramework::STIG,
            Framework::Nist => rustos_security_audit::common::ComplianceFramework::NIST,
            Framework::PciDss => rustos_security_audit::common::ComplianceFramework::PCI_DSS,
            Framework::Iso27001 => rustos_security_audit::common::ComplianceFramework::ISO27001,
            Framework::Soc2 => rustos_security_audit::common::ComplianceFramework::SOC2,
            Framework::Gdpr => rustos_security_audit::common::ComplianceFramework::GDPR,
            Framework::Hipaa => rustos_security_audit::common::ComplianceFramework::HIPAA,
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    
    let context = AuditContext::default();
    let mut scanner = SecurityScanner::new(context, cli.format, cli.output.as_ref().map(|p| p.display().to_string()))
        .with_verbose(cli.verbose);
    
    let findings = if cli.scan {
        scanner.gather_context().await?;
        scanner.engine.run_all().await?
    } else {
        // Load from previous scan if available
        Vec::new()
    };
    
    let reporter = ComplianceReporter::new();
    let output = reporter.generate_report(&findings, cli.framework.into(), cli.format)?;
    
    if let Some(path) = cli.output {
        std::fs::write(path, output)?;
    } else {
        println!("{}", output);
    }
    
    // Print summary
    let summary = reporter.generate_summary(&findings);
    eprintln!("\nCompliance Summary:");
    eprintln!("===================");
    eprintln!("Overall Score: {:.1}%", summary.overall_score);
    
    for (framework, fs) in summary.frameworks {
        eprintln!("\n{}: {:.1}% ({}/{})",
            framework, fs.score, fs.passed, fs.total_controls);
    }
    
    // Check threshold
    if let Some(threshold) = cli.fail_below {
        if summary.overall_score < threshold {
            eprintln!("\n❌ Compliance score {:.1}% below threshold {:.1}%", summary.overall_score, threshold);
            std::process::exit(1);
        }
    }
    
    Ok(())
}