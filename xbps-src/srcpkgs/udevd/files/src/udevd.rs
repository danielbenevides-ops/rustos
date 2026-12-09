use anyhow::Result;
use nix::sys::signal::{self, Signal};
use nix::unistd::{fork, ForkResult, getpid, setsid};
use std::fs;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::thread;
use std::time::Duration;

fn main() -> Result<()> {
    println!("udevd starting...");

    // Daemonize
    match fork()? {
        ForkResult::Parent { .. } => {
            // Parent exits
            std::process::exit(0);
        }
        ForkResult::Child => {
            // Child continues
            setsid()?;

            match fork()? {
                ForkResult::Parent { .. } => std::process::exit(0),
                ForkResult::Child => {
                    // Grandchild continues as daemon
                }
            }
        }
    }

    // Create runtime directories
    fs::create_dir_all("/run/udev")?;
    fs::create_dir_all("/var/run/udev")?;

    // Create socket
    let socket_path = "/run/udev/control";
    if Path::new(socket_path).exists() {
        fs::remove_file(socket_path)?;
    }
    let listener = UnixListener::bind(socket_path)?;

    // Write PID file
    fs::write("/run/udev/udevd.pid", getpid().to_string())?;

    println!("udevd listening on {}", socket_path);

    // Handle signals
    let _ = signal::signal(Signal::SIGTERM, signal::SigHandler::SigDfl);
    let _ = signal::signal(Signal::SIGINT, signal::SigHandler::SigDfl);

    // Main loop - accept connections and handle events
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                thread::spawn(move || {
                    handle_client(stream);
                });
            }
            Err(e) => {
                eprintln!("udevd accept error: {}", e);
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

fn handle_client(mut stream: std::os::unix::net::UnixStream) {
    use std::io::{Read, Write};
    let mut buf = [0u8; 1024];
    match stream.read(&mut buf) {
        Ok(n) => {
            let request = String::from_utf8_lossy(&buf[..n]);
            println!("udevd received: {}", request);
            let _ = stream.write_all(b"OK\n");
        }
        Err(e) => {
            eprintln!("udevd read error: {}", e);
        }
    }
}