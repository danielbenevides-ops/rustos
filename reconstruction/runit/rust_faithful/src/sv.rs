#[cfg(target_family = "unix")]
use crate::{ControlCommand, Result, RunitError, CONTROL_PIPE, OK_PIPE, STATUS_FILE, SUPERVISE_DIR, SvCommand};
#[cfg(target_family = "unix")]
use nix::fcntl::{open, OFlag};
#[cfg(target_family = "unix")]
use nix::sys::stat::Mode;
#[cfg(target_family = "unix")]
use nix::unistd::{close, read, write};
#[cfg(target_family = "unix")]
use std::fs;
#[cfg(target_family = "unix")]
use std::io::{Read, Write};
#[cfg(target_family = "unix")]
use std::os::unix::io::RawFd;
#[cfg(target_family = "unix")]
use std::path::{Path, PathBuf};
#[cfg(target_family = "unix")]
use std::time::Duration;

#[cfg(target_family = "unix")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    
    if args.len() < 3 {
        print_usage();
        std::process::exit(1);
    }
    
    let cmd_str = &args[1];
    let service_dirs = &args[2..];
    
    let cmd = SvCommand::from_str(cmd_str).ok_or_else(|| {
        RunitError::InvalidArg(format!("Unknown command: {}", cmd_str))
    })?;
    
    let mut exit_code = 0;
    
    for service_dir in service_dirs {
        let path = PathBuf::from(service_dir);
        if let Err(e) = execute_command(&path, cmd) {
            eprintln!("sv: {}: {}", service_dir, e);
            exit_code = 1;
        }
    }
    
    std::process::exit(exit_code);
}

#[cfg(target_family = "unix")]
fn execute_command(service_dir: &Path, cmd: SvCommand) -> Result<()> {
    let supervise_dir = service_dir.join(SUPERVISE_DIR);
    
    if !supervise_dir.exists() {
        return Err(RunitError::NotFound(format!(
            "Supervise directory not found: {}",
            supervise_dir.display()
        )));
    }
    
    let control_path = supervise_dir.join(CONTROL_PIPE);
    let ok_path = supervise_dir.join(OK_PIPE);
    let status_path = supervise_dir.join(STATUS_FILE);
    
    match cmd {
        SvCommand::Start => send_control(control_path, ok_path, ControlCommand::Up)?,
        SvCommand::Stop => send_control(control_path, ok_path, ControlCommand::Down)?,
        SvCommand::Restart => {
            send_control(control_path, ok_path, ControlCommand::Down)?;
            std::thread::sleep(Duration::from_millis(100));
            send_control(control_path, ok_path, ControlCommand::Up)?;
        }
        SvCommand::Status => print_status(&status_path)?,
        SvCommand::Up => send_control(control_path, ok_path, ControlCommand::Up)?,
        SvCommand::Down => send_control(control_path, ok_path, ControlCommand::Down)?,
        SvCommand::Once => send_control(control_path, ok_path, ControlCommand::Once)?,
        SvCommand::Pause => send_control(control_path, ok_path, ControlCommand::Pause)?,
        SvCommand::Cont => send_control(control_path, ok_path, ControlCommand::Cont)?,
        SvCommand::Term => send_control(control_path, ok_path, ControlCommand::Term)?,
        SvCommand::Kill => send_control(control_path, ok_path, ControlCommand::Kill)?,
        SvCommand::Exit => send_control(control_path, ok_path, ControlCommand::Exit)?,
        SvCommand::User1 => send_control(control_path, ok_path, ControlCommand::User1)?,
        SvCommand::User2 => send_control(control_path, ok_path, ControlCommand::User2)?,
        SvCommand::Check => check_service(&status_path)?,
        SvCommand::CheckRaw => check_service_raw(&status_path)?,
    }
    
    Ok(())
}

#[cfg(target_family = "unix")]
fn send_control(control_path: PathBuf, ok_path: PathBuf, cmd: ControlCommand) -> Result<()> {
    let control_fd = open(&control_path, OFlag::O_WRONLY, Mode::empty())?;
    write(control_fd, &[cmd.as_byte()])?;
    close(control_fd)?;
    
    let ok_fd = open(&ok_path, OFlag::O_RDONLY, Mode::empty())?;
    let mut buf = [0u8; 1];
    let _ = read(ok_fd, &mut buf)?;
    close(ok_fd)?;
    
    Ok(())
}

#[cfg(target_family = "unix")]
fn print_status(status_path: &Path) -> Result<()> {
    let mut file = fs::File::open(status_path)?;
    let mut data = [0u8; 20];
    file.read_exact(&mut data)?;
    
    let status = parse_status(&data)?;
    
    let state_str = match status.state {
        0 => "down",
        1 => "run",
        2 => "finish",
        _ => "unknown",
    };
    
    let pid = if status.pid != 0 { status.pid.to_string() } else { "-".to_string() };
    let uptime = if status.started_at != 0 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        now.saturating_sub(status.started_at).to_string()
    } else {
        "-".to_string()
    };
    
    let paused = if status.paused { " (paused)" } else { "" };
    let want = if status.want != 0 {
        format!(" want {}", status.want as char)
    } else {
        String::new()
    };
    let normally_down = if status.normally_down { " normally down" } else { "" };
    
    println!("{}pid: {}{} uptime: {}{}{}",
        state_str, pid, paused, uptime, want, normally_down);
    
    Ok(())
}

#[cfg(target_family = "unix")]
fn check_service(status_path: &Path) -> Result<()> {
    let mut file = fs::File::open(status_path)?;
    let mut data = [0u8; 20];
    file.read_exact(&mut data)?;
    
    let status = parse_status(&data)?;
    
    if status.state == 1 && status.pid != 0 {
        std::process::exit(0);
    } else {
        std::process::exit(1);
    }
}

#[cfg(target_family = "unix")]
fn check_service_raw(status_path: &Path) -> Result<()> {
    let mut file = fs::File::open(status_path)?;
    let mut data = [0u8; 20];
    file.read_exact(&mut data)?;
    
    let status = parse_status(&data)?;
    
    println!("{} {} {} {} {} {} {}",
        status.state,
        status.pid,
        status.started_at,
        status.paused as u8,
        status.want,
        status.got_term as u8,
        status.normally_down as u8
    );
    
    Ok(())
}

#[cfg(target_family = "unix")]
fn parse_status(data: &[u8]) -> Result<ServiceStatus> {
    if data.len() < 20 {
        return Err(RunitError::Protocol("Status data too short".into()));
    }
    
    Ok(ServiceStatus {
        state: data[0],
        pid: u32::from_le_bytes([data[1], data[2], data[3], data[4]]),
        started_at: u64::from_le_bytes([
            data[5], data[6], data[7], data[8],
            data[9], data[10], data[11], data[12],
        ]),
        paused: data[13] != 0,
        want: data[14],
        got_term: data[15] != 0,
        normally_down: data[16] != 0,
    })
}

#[cfg(target_family = "unix")]
#[derive(Debug)]
struct ServiceStatus {
    state: u8,
    pid: u32,
    started_at: u64,
    paused: bool,
    want: u8,
    got_term: bool,
    normally_down: bool,
}

#[cfg(target_family = "unix")]
fn print_usage() {
    eprintln!("Usage: sv <command> <service_dir>...");
    eprintln!("Commands:");
    eprintln!("  start     - start service");
    eprintln!("  stop      - stop service");
    eprintln!("  restart   - restart service");
    eprintln!("  status    - show service status");
    eprintln!("  up        - start service (if down)");
    eprintln!("  down      - stop service (if up)");
    eprintln!("  once      - start service once");
    eprintln!("  pause     - pause service");
    eprintln!("  cont      - continue service");
    eprintln!("  term      - send SIGTERM");
    eprintln!("  kill      - send SIGKILL");
    eprintln!("  exit      - exit runsv");
    eprintln!("  1         - send SIGUSR1");
    eprintln!("  2         - send SIGUSR2");
    eprintln!("  check     - check if running (exit 0 if running)");
    eprintln!("  checkraw  - print raw status");
}

#[cfg(not(target_family = "unix"))]
fn main() {
    eprintln!("sv: not supported on this platform");
    std::process::exit(1);
}