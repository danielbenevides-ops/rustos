use std::path::PathBuf;
use clap::{Parser, Subcommand};
use tracing::{info, error};
use tracing_subscriber;
use serde_json;
use udevd_core::{UdevContext};

#[derive(Parser)]
#[command(name = "udevadm", version, about = "udev management tool")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(long, global = true, default_value = "/etc/udev/rules.d")]
    rules_dir: PathBuf,

    #[arg(long, global = true, default_value = "/etc/udev/hwdb.d")]
    hwdb_dir: PathBuf,

    #[arg(long, global = true, default_value = "/run/udev")]
    run_dir: PathBuf,
}

#[derive(Subcommand)]
enum Commands {
    /// Trigger uevents for devices
    Trigger(TriggerArgs),

    /// Wait for udev queue to empty
    Settle(SettleArgs),

    /// Query device information
    Info(InfoArgs),

    /// Test rules against a device
    Test(TestArgs),

    /// Control udev daemon
    Control(ControlArgs),

    /// Query hardware database
    Hwdb(HwdbArgs),

    /// Monitor uevents
    Monitor(MonitorArgs),
}

#[derive(Parser)]
struct TriggerArgs {
    /// Subsystem to trigger
    #[arg(short, long)]
    subsystem: Option<String>,

    /// Device type to trigger
    #[arg(short, long)]
    devtype: Option<String>,

    /// Action to trigger
    #[arg(short, long, default_value = "add")]
    action: String,

    /// Syspath to trigger
    #[arg(short, long)]
    syspath: Option<String>,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Parser)]
struct SettleArgs {
    /// Timeout in seconds
    #[arg(short, long, default_value = "120")]
    timeout: u64,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Parser)]
struct InfoArgs {
    /// Device path
    #[arg(value_name = "DEVICE")]
    device: Option<String>,

    /// Query all info
    #[arg(short = 'a', long)]
    all: bool,

    /// Query specific property
    #[arg(short, long)]
    property: Option<String>,

    /// Export format
    #[arg(short, long, value_parser = clap::value_parser!(ExportFormat))]
    export: Option<ExportFormat>,

    /// Verbose
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Parser)]
struct TestArgs {
    /// Subsystem
    subsystem: String,

    /// Device path
    devpath: String,

    /// Verbose
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Parser)]
struct ControlArgs {
    /// Command
    #[arg(value_enum)]
    command: ControlCommand,
}

#[derive(clap::ValueEnum, Clone, Debug)]
enum ControlCommand {
    Reload,
    Stop,
    LogPriority,
    MaxChildren,
}

#[derive(Parser)]
struct HwdbArgs {
    /// Modalias to query
    modalias: Option<String>,

    /// Query mode
    #[arg(long)]
    query: bool,
}

#[derive(Parser)]
struct MonitorArgs {
    /// Kernel uevents
    #[arg(short, long)]
    kernel: bool,

    /// Udev events
    #[arg(short, long)]
    udev: bool,

    /// Property filter
    #[arg(short, long)]
    property: Option<String>,

    /// Subsystem filter
    #[arg(short, long)]
    subsystem: Option<String>,
}

#[derive(Clone, Copy)]
enum ExportFormat {
    KeyValue,
    Device,
    Json,
}

impl std::str::FromStr for ExportFormat {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "kv" | "key-value" => Ok(ExportFormat::KeyValue),
            "device" => Ok(ExportFormat::Device),
            "json" => Ok(ExportFormat::Json),
            _ => Err(format!("Unknown export format: {}", s)),
        }
    }
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();

    let mut context = UdevContext::new(&cli.rules_dir, &cli.hwdb_dir)?;

    match cli.command {
        Commands::Trigger(args) => cmd_trigger(&mut context, args),
        Commands::Settle(args) => cmd_settle(&mut context, args),
        Commands::Info(args) => cmd_info(&mut context, args),
        Commands::Test(args) => cmd_test(&mut context, args),
        Commands::Control(args) => cmd_control(&mut context, args),
        Commands::Hwdb(args) => cmd_hwdb(&mut context, args),
        Commands::Monitor(args) => cmd_monitor(&mut context, args),
    }
}

fn cmd_trigger(ctx: &mut UdevContext, args: TriggerArgs) -> anyhow::Result<()> {
    info!("trigger: not fully implemented");
    println!("udevadm trigger --subsystem={:?} --action={} --verbose={}",
        args.subsystem, args.action, args.verbose);
    Ok(())
}

fn cmd_settle(ctx: &mut UdevContext, args: SettleArgs) -> anyhow::Result<()> {
    info!("settle: waiting for queue to empty (timeout: {}s)", args.timeout);
    println!("udevadm settle --timeout={} --verbose={}", args.timeout, args.verbose);
    Ok(())
}

fn cmd_info(ctx: &mut UdevContext, args: InfoArgs) -> anyhow::Result<()> {
    if let Some(device_path) = args.device {
        if let Some(device) = ctx.device_db.get_by_devpath(&device_path) {
            let props = &device.props;
            match args.export {
                Some(ExportFormat::Json) => {
                    println!("{}", serde_json::to_string_pretty(props)?);
                }
                Some(ExportFormat::KeyValue) => {
                    println!("P: {}", props.devpath);
                    println!("N: {}", props.devname.as_deref().unwrap_or(""));
                    println!("S: {}", props.subsystem);
                    for (k, v) in &props.properties {
                        println!("E: {}={}", k, v);
                    }
                }
                Some(ExportFormat::Device) => {
                    println!("P: {}", props.devpath);
                    println!("N: {}", props.devname.as_deref().unwrap_or(""));
                    println!("S: {}", props.subsystem);
                    println!("E: ACTION={}", props.action);
                    println!("E: DEVPATH={}", props.devpath);
                    println!("E: SUBSYSTEM={}", props.subsystem);
                    if let Some(dt) = &props.devtype {
                        println!("E: DEVTYPE={}", dt);
                    }
                    println!("E: SEQNUM={}", props.seqnum);
                    if let Some(major) = props.major {
                        println!("E: MAJOR={}", major);
                    }
                    if let Some(minor) = props.minor {
                        println!("E: MINOR={}", minor);
                    }
                    for (k, v) in &props.properties {
                        println!("E: {}={}", k, v);
                    }
                }
                None => {
                    println!("P: {}", props.devpath);
                    println!("N: {}", props.devname.as_deref().unwrap_or(""));
                    println!("S: {}", props.subsystem);
                    if let Some(prop) = args.property {
                        if let Some(val) = props.get(&prop) {
                            println!("{}={}", prop, val);
                        }
                    } else {
                        for (k, v) in &props.properties {
                            println!("E: {}={}", k, v);
                        }
                    }
                }
            }
        } else {
            error!("Device not found: {}", device_path);
            std::process::exit(1);
        }
    } else {
        error!("Device path required");
        std::process::exit(1);
    }
    Ok(())
}

fn cmd_test(ctx: &mut UdevContext, args: TestArgs) -> anyhow::Result<()> {
    info!("test: simulating rules for {} {}", args.subsystem, args.devpath);
    println!("udevadm test {} {}", args.subsystem, args.devpath);
    Ok(())
}

fn cmd_control(ctx: &mut UdevContext, args: ControlArgs) -> anyhow::Result<()> {
    info!("control: {:?}", args.command);
    println!("udevadm control {:?}", args.command);
    Ok(())
}

fn cmd_hwdb(ctx: &mut UdevContext, args: HwdbArgs) -> anyhow::Result<()> {
    if let Some(modalias) = args.modalias {
        if let Some(props) = ctx.hwdb.query(&modalias) {
            for (k, v) in props {
                println!("{}={}", k, v);
            }
        }
    }
    Ok(())
}

fn cmd_monitor(ctx: &mut UdevContext, args: MonitorArgs) -> anyhow::Result<()> {
    info!("monitor: kernel={} udev={}", args.kernel, args.udev);
    println!("udevadm monitor --kernel={} --udev={}", args.kernel, args.udev);
    Ok(())
}