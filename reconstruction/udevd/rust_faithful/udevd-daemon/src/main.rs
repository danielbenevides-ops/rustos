use std::path::PathBuf;
use tokio::sync::mpsc;
use tracing::{info, error};
use udevd_core::{UdevContext, NetlinkListener};

#[cfg(target_os = "linux")]
use tokio::signal::unix::{signal, SignalKind};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args: Vec<String> = std::env::args().collect();
    let mut rules_dir = PathBuf::from("/etc/udev/rules.d");
    let mut hwdb_dir = PathBuf::from("/etc/udev/hwdb.d");
    let mut run_dir = PathBuf::from("/run/udev");
    let mut daemonize = true;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--rules-dir" => {
                i += 1;
                if i < args.len() {
                    rules_dir = PathBuf::from(&args[i]);
                }
            }
            "--hwdb-dir" => {
                i += 1;
                if i < args.len() {
                    hwdb_dir = PathBuf::from(&args[i]);
                }
            }
            "--run-dir" => {
                i += 1;
                if i < args.len() {
                    run_dir = PathBuf::from(&args[i]);
                }
            }
            "--no-daemon" => {
                daemonize = false;
            }
            "-h" | "--help" => {
                print_usage(&args[0]);
                return Ok(());
            }
            _ => {}
        }
        i += 1;
    }

    #[cfg(target_os = "linux")]
    if daemonize {
        daemonize()?;
    }

    std::fs::create_dir_all(&run_dir)?;

    info!("Starting udevd");
    info!("Rules dir: {:?}", rules_dir);
    info!("HWDB dir: {:?}", hwdb_dir);
    info!("Run dir: {:?}", run_dir);

    let mut context = UdevContext::new(&rules_dir, &hwdb_dir)?;

    let device_db = context.device_db.clone();
    context.start_rule_watcher(&rules_dir)?;

    let (netlink, mut uevent_rx) = NetlinkListener::new()?;
    let netlink_handle = tokio::spawn(async move {
        if let Err(e) = netlink.run().await {
            error!("Netlink listener error: {}", e);
        }
    });

    #[cfg(target_os = "linux")]
    let sigterm_rx = setup_signal_handlers();

    info!("udevd started, listening for uevents");

    loop {
        #[cfg(target_os = "linux")]
        let select_result = {
            tokio::select! {
                Some(uevent) = uevent_rx.recv() => {
                    if let Err(e) = context.process_uevent(uevent) {
                        error!("Failed to process uevent: {}", e);
                    }
                    continue;
                }
                _ = sigterm_rx.recv() => {
                    info!("Received shutdown signal");
                    break;
                }
                _ = tokio::signal::ctrl_c() => {
                    info!("Received Ctrl+C");
                    break;
                }
            }
        };

        #[cfg(not(target_os = "linux"))]
        let select_result = {
            tokio::select! {
                Some(uevent) = uevent_rx.recv() => {
                    if let Err(e) = context.process_uevent(uevent) {
                        error!("Failed to process uevent: {}", e);
                    }
                    continue;
                }
                _ = tokio::signal::ctrl_c() => {
                    info!("Received Ctrl+C");
                    break;
                }
            }
        };
    }

    info!("Shutting down udevd");
    device_db.persist(&run_dir)?;
    netlink_handle.abort();

    Ok(())
}

#[cfg(target_os = "linux")]
fn setup_signal_handlers() -> mpsc::Receiver<()> {
    let (sigterm_tx, sigterm_rx) = mpsc::channel(1);
    let mut sigterm = signal(SignalKind::terminate()).expect("Failed to create SIGTERM handler");
    let mut sigint = signal(SignalKind::interrupt()).expect("Failed to create SIGINT handler");

    tokio::spawn(async move {
        tokio::select! {
            _ = sigterm.recv() => { let _ = sigterm_tx.send(()).await; }
            _ = sigint.recv() => { let _ = sigterm_tx.send(()).await; }
        }
    });

    sigterm_rx
}

#[cfg(target_os = "linux")]
fn daemonize() -> anyhow::Result<()> {
    unsafe {
        if libc::fork()? != 0 {
            std::process::exit(0);
        }
        libc::setsid();
        if libc::fork()? != 0 {
            std::process::exit(0);
        }
        libc::chdir(b"/\0".as_ptr() as *const i8)?;
        libc::umask(0);
        for fd in 0..3 {
            let _ = libc::close(fd);
        }
        let null_fd = libc::open(b"/dev/null\0".as_ptr() as *const i8, libc::O_RDWR);
        if null_fd >= 0 {
            libc::dup2(null_fd, 0);
            libc::dup2(null_fd, 1);
            libc::dup2(null_fd, 2);
            if null_fd > 2 {
                libc::close(null_fd);
            }
        }
    }
    Ok(())
}

fn print_usage(program: &str) {
    eprintln!("Usage: {} [options]", program);
    eprintln!("Options:");
    eprintln!("  --rules-dir <dir>   Rules directory (default: /etc/udev/rules.d)");
    eprintln!("  --hwdb-dir <dir>    HWDB directory (default: /etc/udev/hwdb.d)");
    eprintln!("  --run-dir <dir>     Run directory (default: /run/udev)");
    eprintln!("  --no-daemon         Run in foreground");
    eprintln!("  -h, --help          Show this help");
}