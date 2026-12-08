//! sv-deps - Service dependency graph visualization for runit

use std::path::PathBuf;
use clap::{Parser, Subcommand, ValueEnum};
use runit_core::{Config, ServiceDir};
use runit_deps::{DependencyGraph, DependencyResolver, DependencyType};
use petgraph::dot::{Dot, Config as DotConfig};
use anyhow::Result;
use tracing::{info, error};

#[derive(Parser)]
#[command(name = "sv-deps", version, about = "Service dependency graph for runit")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Service directory
    #[arg(short, long, default_value = "/etc/runit/sv")]
    service_dir: PathBuf,

    /// Output format
    #[arg(short, long, value_enum, default_value = "text")]
    format: OutputFormat,

    /// Output file
    #[arg(short, long)]
    output: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Commands {
    /// Show dependency tree for a service
    Tree {
        service: String,
        /// Show reverse dependencies (dependents)
        #[arg(short, long)]
        reverse: bool,
        /// Depth limit
        #[arg(short, long, default_value = "10")]
        depth: usize,
    },
    /// List all dependencies
    List {
        /// Show as flat list
        #[arg(short, long)]
        flat: bool,
    },
    /// Check for circular dependencies
    Check {
        /// Service to check (default: all)
        service: Option<String>,
    },
    /// Export as GraphViz DOT
    Dot {
        /// Service to export (default: all)
        service: Option<String>,
    },
    /// Show startup order
    Startup {
        /// Show parallel groups
        #[arg(short, long)]
        parallel: bool,
    },
    /// Show shutdown order
    Shutdown,
    /// Analyze dependency graph
    Analyze {
        /// Find bottlenecks
        #[arg(short, long)]
        bottlenecks: bool,
        /// Find isolated services
        #[arg(short, long)]
        isolated: bool,
    },
}

#[derive(ValueEnum, Clone, Copy)]
enum OutputFormat {
    Text,
    Json,
    Dot,
    Mermaid,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt()
        .with_env_filter("info")
        .init();

    let service_dir = ServiceDir::new(cli.service_dir);
    service_dir.scan()?;

    // Build dependency graph
    let mut graph = DependencyGraph::new();
    let mut resolver = DependencyResolver::new();
    
    for (name, service) in &service_dir.services {
        graph.add_service(service)?;
        resolver.add_service(service.clone())?;
    }

    match cli.command {
        Commands::Tree { service, reverse, depth } => {
            show_tree(&graph, &service, reverse, depth, cli.format, cli.output.as_deref()).await?;
        }
        Commands::List { flat } => {
            list_deps(&graph, flat, cli.format, cli.output.as_deref()).await?;
        }
        Commands::Check { service } => {
            check_cycles(&graph, service.as_deref(), cli.format, cli.output.as_deref()).await?;
        }
        Commands::Dot { service } => {
            export_dot(&graph, service.as_deref(), cli.output.as_deref()).await?;
        }
        Commands::Startup { parallel } => {
            show_startup_order(&resolver, parallel, cli.format, cli.output.as_deref()).await?;
        }
        Commands::Shutdown => {
            show_shutdown_order(&resolver, cli.format, cli.output.as_deref()).await?;
        }
        Commands::Analyze { bottlenecks, isolated } => {
            analyze_graph(&resolver, bottlenecks, isolated, cli.format, cli.output.as_deref()).await?;
        }
    }

    Ok(())
}

async fn show_tree(
    graph: &DependencyGraph,
    service: &str,
    reverse: bool,
    depth: usize,
    format: OutputFormat,
    output: Option<&std::path::Path>,
) -> Result<()> {
    let deps = if reverse {
        graph.dependents(service)?
    } else {
        graph.dependencies(service)?
    };

    match format {
        OutputFormat::Text => {
            println!("Dependency tree for {} ({}):", service, if reverse { "dependents" } else { "dependencies" });
            print_tree(&deps, 0, depth)?;
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&deps)?;
            write_output(&json, output)?;
        }
        OutputFormat::Dot => {
            let dot = format_graphviz_tree(graph, service, reverse);
            write_output(&dot, output)?;
        }
        OutputFormat::Mermaid => {
            let mermaid = format_mermaid_tree(graph, service, reverse);
            write_output(&mermaid, output)?;
        }
    }

    Ok(())
}

fn print_tree(deps: &[String], level: usize, max_depth: usize) -> Result<()> {
    if level > max_depth {
        return Ok(());
    }
    
    for dep in deps {
        println!("{}{}", "  ".repeat(level), dep);
        // Would need recursive lookup for full tree
    }
    Ok(())
}

fn format_graphviz_tree(graph: &DependencyGraph, service: &str, reverse: bool) -> String {
    let mut dot = String::new();
    dot.push_str("digraph deps {\n");
    dot.push_str("  rankdir=LR;\n");
    dot.push_str("  node [shape=box];\n");
    
    // Add nodes and edges for the service and its dependencies
    let deps = if reverse {
        graph.dependents(service).unwrap_or_default()
    } else {
        graph.dependencies(service).unwrap_or_default()
    };
    
    dot.push_str(&format!("  \"{}\";\n", service));
    for dep in deps {
        dot.push_str(&format!("  \"{}\";\n", dep));
        if reverse {
            dot.push_str(&format!("  \"{}\" -> \"{}\";\n", dep, service));
        } else {
            dot.push_str(&format!("  \"{}\" -> \"{}\";\n", service, dep));
        }
    }
    
    dot.push_str("}\n");
    dot
}

fn format_mermaid_tree(graph: &DependencyGraph, service: &str, reverse: bool) -> String {
    let mut mermaid = String::new();
    mermaid.push_str("graph LR\n");
    
    let deps = if reverse {
        graph.dependents(service).unwrap_or_default()
    } else {
        graph.dependencies(service).unwrap_or_default()
    };
    
    for dep in deps {
        if reverse {
            mermaid.push_str(&format!("  {} --> {}\n", dep, service));
        } else {
            mermaid.push_str(&format!("  {} --> {}\n", service, dep));
        }
    }
    
    mermaid
}

async fn list_deps(
    graph: &DependencyGraph,
    flat: bool,
    format: OutputFormat,
    output: Option<&std::path::Path>,
) -> Result<()> {
    let services = graph.services();
    
    match format {
        OutputFormat::Text => {
            for service in services {
                let deps = graph.dependencies(&service).unwrap_or_default();
                if flat {
                    for dep in deps {
                        println!("{} -> {}", service, dep);
                    }
                } else {
                    println!("{}:", service);
                    for dep in deps {
                        println!("  {}", dep);
                    }
                }
            }
        }
        OutputFormat::Json => {
            let mut map = serde_json::Map::new();
            for service in services {
                let deps = graph.dependencies(&service).unwrap_or_default();
                map.insert(service, serde_json::Value::Array(deps.into_iter().map(serde_json::Value::String).collect()));
            }
            let json = serde_json::to_string_pretty(&map)?;
            write_output(&json, output)?;
        }
        OutputFormat::Dot => {
            let mut dot = String::new();
            dot.push_str("digraph deps {\n");
            dot.push_str("  rankdir=LR;\n");
            
            for service in services {
                let deps = graph.dependencies(&service).unwrap_or_default();
                for dep in deps {
                    dot.push_str(&format!("  \"{}\" -> \"{}\";\n", service, dep));
                }
            }
            
            dot.push_str("}\n");
            write_output(&dot, output)?;
        }
        OutputFormat::Mermaid => {
            let mut mermaid = String::new();
            mermaid.push_str("graph LR\n");
            
            for service in services {
                let deps = graph.dependencies(&service).unwrap_or_default();
                for dep in deps {
                    mermaid.push_str(&format!("  {} --> {}\n", service, dep));
                }
            }
            
            write_output(&mermaid, output)?;
        }
    }

    Ok(())
}

async fn check_cycles(
    graph: &DependencyGraph,
    service: Option<&str>,
    format: OutputFormat,
    output: Option<&std::path::Path>,
) -> Result<()> {
    let cycles = if let Some(svc) = service {
        graph.find_cycles().into_iter()
            .filter(|c| c.contains(&svc.to_string()))
            .collect()
    } else {
        graph.find_cycles()
    };

    match format {
        OutputFormat::Text => {
            if cycles.is_empty() {
                println!("No circular dependencies found");
            } else {
                println!("Found {} circular dependency(ies):", cycles.len());
                for (i, cycle) in cycles.iter().enumerate() {
                    println!("  Cycle {}: {}", i + 1, cycle.join(" -> "));
                }
            }
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&cycles)?;
            write_output(&json, output)?;
        }
        OutputFormat::Dot => {
            let mut dot = String::new();
            dot.push_str("digraph cycles {\n");
            dot.push_str("  rankdir=LR;\n");
            dot.push_str("  node [shape=box, color=red];\n");
            
            for (i, cycle) in cycles.iter().enumerate() {
                for (j, svc) in cycle.iter().enumerate() {
                    let next = cycle[(j + 1) % cycle.len()];
                    dot.push_str(&format!("  \"{}\" -> \"{}\" [label=\"cycle {}\"];\n", svc, next, i + 1));
                }
            }
            
            dot.push_str("}\n");
            write_output(&dot, output)?;
        }
        OutputFormat::Mermaid => {
            let mut mermaid = String::new();
            mermaid.push_str("graph LR\n");
            
            for (i, cycle) in cycles.iter().enumerate() {
                for (j, svc) in cycle.iter().enumerate() {
                    let next = cycle[(j + 1) % cycle.len()];
                    mermaid.push_str(&format!("  {} --> {} [label=\"cycle {}\"]\n", svc, next, i + 1));
                }
            }
            
            write_output(&mermaid, output)?;
        }
    }

    Ok(())
}

async fn export_dot(
    graph: &DependencyGraph,
    service: Option<&str>,
    output: Option<&std::path::Path>,
) -> Result<()> {
    let dot = if let Some(svc) = service {
        format_graphviz_tree(graph, svc, false)
    } else {
        let mut dot = String::new();
        dot.push_str("digraph deps {\n");
        dot.push_str("  rankdir=LR;\n");
        
        for service in graph.services() {
            let deps = graph.dependencies(service).unwrap_or_default();
            for dep in deps {
                dot.push_str(&format!("  \"{}\" -> \"{}\";\n", service, dep));
            }
        }
        
        dot.push_str("}\n");
        dot
    };
    
    write_output(&dot, output)?;
    Ok(())
}

async fn show_startup_order(
    resolver: &DependencyResolver,
    parallel: bool,
    format: OutputFormat,
    output: Option<&std::path::Path>,
) -> Result<()> {
    let order = resolver.resolve()?;
    
    match format {
        OutputFormat::Text => {
            if parallel {
                println!("Parallel startup groups:");
                for (i, group) in order.parallel_groups.iter().enumerate() {
                    println!("  Stage {}: {}", i + 1, group.join(", "));
                }
            } else {
                println!("Startup order:");
                for (i, service) in order.startup_order.iter().enumerate() {
                    println!("  {}. {}", i + 1, service);
                }
            }
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&order)?;
            write_output(&json, output)?;
        }
        OutputFormat::Dot => {
            let mut dot = String::new();
            dot.push_str("digraph startup {\n");
            dot.push_str("  rankdir=TB;\n");
            
            for (i, group) in order.parallel_groups.iter().enumerate() {
                dot.push_str(&format!("  subgraph cluster_{} {{\n", i));
                dot.push_str(&format!("    label=\"Stage {}\";\n", i + 1));
                for service in group {
                    dot.push_str(&format!("    \"{}\";\n", service));
                }
                dot.push_str("  }\n");
            }
            
            // Add edges between stages
            for i in 1..order.parallel_groups.len() {
                for from in &order.parallel_groups[i - 1] {
                    for to in &order.parallel_groups[i] {
                        dot.push_str(&format!("  \"{}\" -> \"{}\";\n", from, to));
                    }
                }
            }
            
            dot.push_str("}\n");
            write_output(&dot, output)?;
        }
        OutputFormat::Mermaid => {
            let mut mermaid = String::new();
            mermaid.push_str("graph TB\n");
            
            for (i, group) in order.parallel_groups.iter().enumerate() {
                mermaid.push_str(&format!("  subgraph Stage{} [Stage {}]\n", i + 1, i + 1));
                for service in group {
                    mermaid.push_str(&format!("    {}\n", service));
                }
                mermaid.push_str("  end\n");
            }
            
            for i in 1..order.parallel_groups.len() {
                for from in &order.parallel_groups[i - 1] {
                    for to in &order.parallel_groups[i] {
                        mermaid.push_str(&format!("  {} --> {}\n", from, to));
                    }
                }
            }
            
            write_output(&mermaid, output)?;
        }
    }

    Ok(())
}

async fn show_shutdown_order(
    resolver: &DependencyResolver,
    format: OutputFormat,
    output: Option<&std::path::Path>,
) -> Result<()> {
    let order = resolver.resolve()?;
    
    match format {
        OutputFormat::Text => {
            println!("Shutdown order:");
            for (i, service) in order.shutdown_order.iter().enumerate() {
                println!("  {}. {}", i + 1, service);
            }
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&order.shutdown_order)?;
            write_output(&json, output)?;
        }
        OutputFormat::Dot => {
            let mut dot = String::new();
            dot.push_str("digraph shutdown {\n");
            dot.push_str("  rankdir=TB;\n");
            
            for (i, service) in order.shutdown_order.iter().enumerate() {
                dot.push_str(&format!("  \"{}\" [label=\"{}. {}\"];\n", service, i + 1, service));
            }
            
            for i in 1..order.shutdown_order.len() {
                dot.push_str(&format!("  \"{}\" -> \"{}\";\n", order.shutdown_order[i], order.shutdown_order[i - 1]));
            }
            
            dot.push_str("}\n");
            write_output(&dot, output)?;
        }
        OutputFormat::Mermaid => {
            let mut mermaid = String::new();
            mermaid.push_str("graph TB\n");
            
            for (i, service) in order.shutdown_order.iter().enumerate() {
                mermaid.push_str(&format!("  {}[{}. {}]\n", service, i + 1, service));
            }
            
            for i in 1..order.shutdown_order.len() {
                mermaid.push_str(&format!("  {} --> {}\n", order.shutdown_order[i], order.shutdown_order[i - 1]));
            }
            
            write_output(&mermaid, output)?;
        }
    }

    Ok(())
}

async fn analyze_graph(
    resolver: &DependencyResolver,
    bottlenecks: bool,
    isolated: bool,
    format: OutputFormat,
    output: Option<&std::path::Path>,
) -> Result<()> {
    let analyzer = runit_deps::DependencyAnalyzer::new(resolver.clone());
    let report = analyzer.report();
    
    match format {
        OutputFormat::Text => {
            println!("Dependency Analysis Report");
            println!("=========================");
            println!("Total services: {}", report.total_services);
            println!("Max depth: {}", report.max_depth);
            println!("Longest chain: {}", report.longest_chain);
            
            if bottlenecks {
                println!("\nBottlenecks (many dependents):");
                for svc in &report.bottlenecks {
                    let crit = &report.criticality[svc];
                    println!("  {}: {} dependents", svc, crit.dependent_count);
                }
            }
            
            if isolated {
                println!("\nIsolated services (no dependencies):");
                for svc in &report.isolated_services {
                    println!("  {}", svc);
                }
            }
            
            println!("\nCriticality:");
            for (svc, crit) in &report.criticality {
                println!("  {}: deps={}, dependents={}, fan_in={}, fan_out={}", 
                    svc, crit.dependency_count, crit.dependent_count, crit.fan_in, crit.fan_out);
            }
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&report)?;
            write_output(&json, output)?;
        }
        OutputFormat::Dot => {
            // Generate DOT for criticality visualization
            let mut dot = String::new();
            dot.push_str("digraph criticality {\n");
            dot.push_str("  rankdir=LR;\n");
            
            for (svc, crit) in &report.criticality {
                let color = if crit.dependent_count > 5 { "red" } else if crit.dependent_count > 2 { "orange" } else { "green" };
                dot.push_str(&format!("  \"{}\" [label=\"{} ({},{})\", color={}];\n", svc, svc, crit.dependency_count, crit.dependent_count, color));
            }
            
            for service in resolver.services.keys() {
                let deps = resolver.graph.dependencies(service).unwrap_or_default();
                for dep in deps {
                    dot.push_str(&format!("  \"{}\" -> \"{}\";\n", service, dep));
                }
            }
            
            dot.push_str("}\n");
            write_output(&dot, output)?;
        }
        OutputFormat::Mermaid => {
            let mut mermaid = String::new();
            mermaid.push_str("graph LR\n");
            
            for (svc, crit) in &report.criticality {
                let style = if crit.dependent_count > 5 { ":::bottleneck" } else if crit.dependent_count > 2 { ":::warning" } else { ":::ok" };
                mermaid.push_str(&format!("  {}{} [{} ({},{})]\n", svc, style, svc, crit.dependency_count, crit.dependent_count));
            }
            
            mermaid.push_str("  classDef bottleneck fill:#ff6b6b;\n");
            mermaid.push_str("  classDef warning fill:#ffd93d;\n");
            mermaid.push_str("  classDef ok fill:#6bcb77;\n");
            
            write_output(&mermaid, output)?;
        }
    }

    Ok(())
}

fn write_output(content: &str, output: Option<&std::path::Path>) -> Result<()> {
    if let Some(path) = output {
        std::fs::write(path, content)?;
    } else {
        print!("{}", content);
    }
    Ok(())
}