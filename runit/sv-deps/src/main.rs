//! sv-deps - Service dependency analysis for runit

use std::path::PathBuf;
use clap::{Parser, Subcommand, ValueEnum};
use runit_core::{Error, Result, Service};
use runit_deps::{DependencyGraph, DependencyResolver, DependencyAnalyzer, StartupPlanner, ShutdownPlanner};
use tracing::{error, info, Level};
use tracing_subscriber::FmtSubscriber;

#[derive(Parser)]
#[command(name = "sv-deps", version, about = "Service dependency analysis for runit")]
struct Cli {
    /// Service directory
    #[arg(short, long, default_value = "/etc/runit/sv")]
    service_dir: PathBuf,

    /// Log level
    #[arg(short, long, default_value = "info")]
    log_level: Level,

    /// Output format
    #[arg(short, long, default_value = "text")]
    format: OutputFormat,

    /// Subcommand
    #[command(subcommand)]
    command: Commands,
}

#[derive(ValueEnum, Clone, Copy)]
enum OutputFormat {
    Text,
    Json,
    Yaml,
    Dot,
}

#[derive(Subcommand)]
enum Commands {
    /// Show dependency graph
    Graph {
        /// Service to show deps for (empty for all)
        service: Option<String>,
    },
    /// Check for cycles
    CheckCycles,
    /// Show startup order
    StartupOrder,
    /// Show shutdown order
    ShutdownOrder,
    /// Show parallel startup groups
    ParallelGroups,
    /// Show service criticality
    Criticality {
        /// Service name
        service: String,
    },
    /// Find bottlenecks
    Bottlenecks {
        /// Minimum dependents to be considered bottleneck
        #[arg(short, long, default_value = "3")]
        threshold: usize,
    },
    /// Show isolated services
    Isolated,
    /// Show dependency depths
    Depths,
    /// Generate full report
    Report,
    /// Export as Graphviz DOT
    ExportDot {
        /// Output file
        #[arg(short, long)]
        output: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let subscriber = FmtSubscriber::builder()
        .with_max_level(cli.log_level)
        .finish();
    tracing::subscriber::set_global_default(subscriber)
        .expect("Failed to set tracing subscriber");

    // Load services
    let mut graph = DependencyGraph::new();
    let mut resolver = DependencyResolver::new();

    for entry in std::fs::read_dir(&cli.service_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            if let Ok(service) = Service::load_from_dir(&path) {
                let name = service.name.clone();
                graph.add_service(&service)?;
                resolver.add_service(service)?;
            }
        }
    }

    match cli.command {
        Commands::Graph { service } => {
            if let Some(svc) = service {
                show_service_graph(&graph, &svc, cli.format)?;
            } else {
                show_full_graph(&graph, cli.format)?;
            }
        }
        Commands::CheckCycles => {
            check_cycles(&graph, cli.format)?;
        }
        Commands::StartupOrder => {
            show_startup_order(&graph, cli.format)?;
        }
        Commands::ShutdownOrder => {
            show_shutdown_order(&graph, cli.format)?;
        }
        Commands::ParallelGroups => {
            show_parallel_groups(&resolver, cli.format)?;
        }
        Commands::Criticality { service } => {
            show_criticality(&resolver, &service, cli.format)?;
        }
        Commands::Bottlenecks { threshold } => {
            show_bottlenecks(&resolver, threshold, cli.format)?;
        }
        Commands::Isolated => {
            show_isolated(&resolver, cli.format)?;
        }
        Commands::Depths => {
            show_depths(&resolver, cli.format)?;
        }
        Commands::Report => {
            generate_report(&resolver, cli.format)?;
        }
        Commands::ExportDot { output } => {
            export_dot(&graph, &output, cli.format)?;
        }
    }

    Ok(())
}

fn show_service_graph(graph: &DependencyGraph, service: &str, format: OutputFormat) -> Result<()> {
    match format {
        OutputFormat::Json => {
            let deps = graph.dependencies(service)?;
            let dependents = graph.dependents(service)?;
            let output = serde_json::json!({
                "service": service,
                "dependencies": deps,
                "dependents": dependents,
            });
            println!("{}", serde_json::to_string_pretty(&output)?);
        }
        OutputFormat::Yaml => {
            let deps = graph.dependencies(service)?;
            let dependents = graph.dependents(service)?;
            let output = serde_json::json!({
                "service": service,
                "dependencies": deps,
                "dependents": dependents,
            });
            println!("{}", serde_yaml::to_string(&output)?);
        }
        OutputFormat::Dot => {
            println!("digraph {} {{", service);
            for dep in graph.dependencies(service)? {
                println!("  \"{}\" -> \"{}\";", service, dep);
            }
            for dep in graph.dependents(service)? {
                println!("  \"{}\" -> \"{}\";", dep, service);
            }
            println!("}}");
        }
        OutputFormat::Text => {
            println!("Dependencies of {}:", service);
            for dep in graph.dependencies(service)? {
                println!("  -> {}", dep);
            }
            println!("\nDependents of {}:", service);
            for dep in graph.dependents(service)? {
                println!("  <- {}", dep);
            }
        }
    }
    Ok(())
}

fn show_full_graph(graph: &DependencyGraph, format: OutputFormat) -> Result<()> {
    match format {
        OutputFormat::Dot => {
            println!("digraph runit {{");
            for service in graph.services() {
                for dep in graph.dependencies(&service)? {
                    println!("  \"{}\" -> \"{}\";", service, dep);
                }
            }
            println!("}}");
        }
        OutputFormat::Json | OutputFormat::Yaml => {
            let mut all = serde_json::Map::new();
            for service in graph.services() {
                let deps = graph.dependencies(&service)?;
                all.insert(service, serde_json::Value::Array(
                    deps.into_iter().map(serde_json::Value::String).collect()
                ));
            }
            let value = serde_json::Value::Object(all);
            if format == OutputFormat::Json {
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("{}", serde_yaml::to_string(&value)?);
            }
        }
        OutputFormat::Text => {
            for service in graph.services() {
                println!("{}:", service);
                for dep in graph.dependencies(&service)? {
                    println!("  -> {}", dep);
                }
            }
        }
    }
    Ok(())
}

fn check_cycles(graph: &DependencyGraph, format: OutputFormat) -> Result<()> {
    if graph.has_cycles() {
        let cycles = graph.find_cycles();
        match format {
            OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&cycles)?),
            OutputFormat::Yaml => println!("{}", serde_yaml::to_string(&cycles)?),
            _ => {
                println!("Cycles detected:");
                for cycle in cycles {
                    println!("  {}", cycle.join(" -> "));
                }
            }
        }
    } else {
        println!("No cycles detected");
    }
    Ok(())
}

fn show_startup_order(graph: &DependencyGraph, format: OutputFormat) -> Result<()> {
    let order = graph.topological_order()?;
    match format {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&order)?),
        OutputFormat::Yaml => println!("{}", serde_yaml::to_string(&order)?),
        _ => {
            println!("Startup order:");
            for (i, svc) in order.iter().enumerate() {
                println!("  {}. {}", i + 1, svc);
            }
        }
    }
    Ok(())
}

fn show_shutdown_order(graph: &DependencyGraph, format: OutputFormat) -> Result<()> {
    let order = graph.reverse_topological_order()?;
    match format {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&order)?),
        OutputFormat::Yaml => println!("{}", serde_yaml::to_string(&order)?),
        _ => {
            println!("Shutdown order:");
            for (i, svc) in order.iter().enumerate() {
                println!("  {}. {}", i + 1, svc);
            }
        }
    }
    Ok(())
}

fn show_parallel_groups(resolver: &DependencyResolver, format: OutputFormat) -> Result<()> {
    let resolved = resolver.resolve()?;
    match format {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&resolved.parallel_groups)?),
        OutputFormat::Yaml => println!("{}", serde_yaml::to_string(&resolved.parallel_groups)?),
        _ => {
            println!("Parallel startup groups:");
            for (i, group) in resolved.parallel_groups.iter().enumerate() {
                println!("  Stage {}: {}", i + 1, group.join(", "));
            }
        }
    }
    Ok(())
}

fn show_criticality(resolver: &DependencyResolver, service: &str, format: OutputFormat) -> Result<()> {
    let analyzer = DependencyAnalyzer::new(resolver.clone());
    let crit = analyzer.criticality(service);
    
    match format {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&crit)?),
        OutputFormat::Yaml => println!("{}", serde_yaml::to_string(&crit)?),
        _ => {
            println!("Criticality for {}:", service);
            println!("  Dependencies: {}", crit.dependency_count);
            println!("  Dependents: {}", crit.dependent_count);
            println!("  Is leaf: {}", crit.is_leaf);
            println!("  Is root: {}", crit.is_root);
            println!("  Fan-in: {}", crit.fan_in);
            println!("  Fan-out: {}", crit.fan_out);
        }
    }
    Ok(())
}

fn show_bottlenecks(resolver: &DependencyResolver, threshold: usize, format: OutputFormat) -> Result<()> {
    let analyzer = DependencyAnalyzer::new(resolver.clone());
    let bottlenecks = analyzer.bottlenecks(threshold);
    
    match format {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&bottlenecks)?),
        OutputFormat::Yaml => println!("{}", serde_yaml::to_string(&bottlenecks)?),
        _ => {
            println!("Bottlenecks (threshold: {}):", threshold);
            for svc in bottlenecks {
                println!("  {}", svc);
            }
        }
    }
    Ok(())
}

fn show_isolated(resolver: &DependencyResolver, format: OutputFormat) -> Result<()> {
    let analyzer = DependencyAnalyzer::new(resolver.clone());
    let isolated = analyzer.isolated();
    
    match format {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&isolated)?),
        OutputFormat::Yaml => println!("{}", serde_yaml::to_string(&isolated)?),
        _ => {
            println!("Isolated services:");
            for svc in isolated {
                println!("  {}", svc);
            }
        }
    }
    Ok(())
}

fn show_depths(resolver: &DependencyResolver, format: OutputFormat) -> Result<()> {
    let analyzer = DependencyAnalyzer::new(resolver.clone());
    let depths = analyzer.dependency_depths();
    
    match format {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&depths)?),
        OutputFormat::Yaml => println!("{}", serde_yaml::to_string(&depths)?),
        _ => {
            println!("Dependency depths:");
            let mut sorted: Vec<_> = depths.into_iter().collect();
            sorted.sort_by_key(|(_, d)| std::cmp::Reverse(*d));
            for (svc, depth) in sorted {
                println!("  {}: {}", svc, depth);
            }
        }
    }
    Ok(())
}

fn generate_report(resolver: &DependencyResolver, format: OutputFormat) -> Result<()> {
    let analyzer = DependencyAnalyzer::new(resolver.clone());
    let report = analyzer.report();
    
    match format {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&report)?),
        OutputFormat::Yaml => println!("{}", serde_yaml::to_string(&report)?),
        _ => {
            println!("Dependency Analysis Report");
            println!("==========================");
            println!("Total services: {}", report.total_services);
            println!("Max depth: {}", report.max_depth);
            println!("Longest chain: {}", report.longest_chain);
            println!("\nIsolated services: {}", report.isolated_services.join(", "));
            println!("Bottlenecks: {}", report.bottlenecks.join(", "));
        }
    }
    Ok(())
}

fn export_dot(graph: &DependencyGraph, output: &PathBuf, _format: OutputFormat) -> Result<()> {
    let mut dot = String::new();
    dot.push_str("digraph runit {\n");
    dot.push_str("  rankdir=LR;\n");
    dot.push_str("  node [shape=box];\n");
    
    for service in graph.services() {
        for dep in graph.dependencies(&service)? {
            dot.push_str(&format!("  \"{}\" -> \"{}\";\n", service, dep));
        }
    }
    
    dot.push_str("}\n");
    std::fs::write(output, dot)?;
    println!("DOT file written to {:?}", output);
    Ok(())
}