//! ls - list directory contents

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use uucore::error::{UResult, USimpleError};
use uucore::format_usage;

const USAGE: &str = "ls [OPTION]... [FILE]...";

pub fn ls(args: &[String]) -> i32 {
    let matches = match uucore::parse_args(args, USAGE, &[
        "-l", "-a", "-A", "-h", "-R", "-r", "-t", "-S",
        "--long", "--all", "--almost-all", "--human-readable",
        "--recursive", "--reverse", "--time", "--size",
        "--help", "--version"
    ]) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{}", e);
            return 1;
        }
    };

    if matches.options.contains(&"-h".to_string()) || matches.options.contains(&"--help".to_string()) {
        print_help();
        return 0;
    }

    if matches.options.contains(&"--version".to_string()) {
        println!("ls (rustos-coreutils) 0.1.0");
        return 0;
    }

    let long_format = matches.options.contains(&"-l".to_string()) || matches.options.contains(&"--long".to_string());
    let show_all = matches.options.contains(&"-a".to_string()) || matches.options.contains(&"--all".to_string());
    let almost_all = matches.options.contains(&"-A".to_string()) || matches.options.contains(&"--almost-all".to_string());
    let human_readable = matches.options.contains(&"-h".to_string()) || matches.options.contains(&"--human-readable".to_string());
    let recursive = matches.options.contains(&"-R".to_string()) || matches.options.contains(&"--recursive".to_string());
    let reverse = matches.options.contains(&"-r".to_string()) || matches.options.contains(&"--reverse".to_string());
    let sort_by_time = matches.options.contains(&"-t".to_string()) || matches.options.contains(&"--time".to_string());
    let sort_by_size = matches.options.contains(&"-S".to_string()) || matches.options.contains(&"--size".to_string());

    let paths: Vec<&str> = if matches.free.is_empty() {
        vec!["."]
    } else {
        matches.free.iter().map(|s| s.as_str()).collect()
    };

    let mut exit_code = 0;
    let mut first = true;

    for path in paths {
        if paths.len() > 1 {
            if !first {
                println!();
            }
            println!("{}:", path);
            first = false;
        }

        if let Err(e) = list_dir(path, long_format, show_all, almost_all, human_readable, recursive, reverse, sort_by_time, sort_by_size) {
            eprintln!("ls: {}: {}", path, e);
            exit_code = 1;
        }
    }

    exit_code
}

fn list_dir(
    path: &str,
    long_format: bool,
    show_all: bool,
    almost_all: bool,
    human_readable: bool,
    recursive: bool,
    reverse: bool,
    sort_by_time: bool,
    sort_by_size: bool,
) -> UResult<()> {
    let path = Path::new(path);
    let mut entries: Vec<_> = fs::read_dir(path)?
        .filter_map(|e| e.ok())
        .collect();

    // Filter entries
    entries.retain(|e| {
        let name = e.file_name();
        let name_str = name.to_string_lossy();
        if show_all {
            true
        } else if almost_all {
            name_str != "." && name_str != ".."
        } else {
            !name_str.starts_with('.')
        }
    });

    // Sort entries
    entries.sort_by(|a, b| {
        let a_name = a.file_name();
        let b_name = b.file_name();

        let cmp = if sort_by_time {
            let a_time = a.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH);
            let b_time = b.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH);
            b_time.cmp(&a_time) // newest first
        } else if sort_by_size {
            let a_size = a.metadata().map(|m| m.len()).unwrap_or(0);
            let b_size = b.metadata().map(|m| m.len()).unwrap_or(0);
            b_size.cmp(&a_size) // largest first
        } else {
            a_name.cmp(&b_name)
        };

        if reverse { cmp.reverse() } else { cmp }
    });

    for entry in &entries {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();

        if long_format {
            print_long_entry(entry, human_readable)?;
        } else {
            println!("{}", name_str);
        }
    }

    // Recursive listing
    if recursive {
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str != "." && name_str != ".." {
                    println!();
                    println!("{}:", path.display());
                    if let Err(e) = list_dir(
                        &path.to_string_lossy(),
                        long_format, show_all, almost_all,
                        human_readable, recursive, reverse,
                        sort_by_time, sort_by_size
                    ) {
                        eprintln!("ls: {}: {}", path.display(), e);
                    }
                }
            }
        }
    }

    Ok(())
}

fn print_long_entry(entry: &fs::DirEntry, human_readable: bool) -> UResult<()> {
    let metadata = entry.metadata()?;
    let file_type = metadata.file_type();
    let mode = metadata.permissions().mode();
    let nlink = metadata.nlink();
    let uid = metadata.uid();
    let gid = metadata.gid();
    let size = metadata.len();
    let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
    let name = entry.file_name();
    let name_str = name.to_string_lossy();

    // File type
    let type_char = if file_type.is_dir() { 'd' }
        else if file_type.is_symlink() { 'l' }
        else if file_type.is_block_device() { 'b' }
        else if file_type.is_char_device() { 'c' }
        else if file_type.is_fifo() { 'p' }
        else if file_type.is_socket() { 's' }
        else { '-' };

    // Permissions
    let perms = format_perms(mode);

    // Size
    let size_str = if human_readable { human_size(size) } else { size.to_string() };

    // Time
    let time_str = format_time(modified);

    println!("{}{} {} {:>4} {:>4} {:>8} {} {}", type_char, perms, nlink, uid, gid, size_str, time_str, name_str);

    Ok(())
}

fn format_perms(mode: u32) -> String {
    let mut perms = String::new();
    // User
    perms.push(if mode & 0o400 != 0 { 'r' } else { '-' });
    perms.push(if mode & 0o200 != 0 { 'w' } else { '-' });
    perms.push(if mode & 0o100 != 0 { 'x' } else { '-' });
    // Group
    perms.push(if mode & 0o040 != 0 { 'r' } else { '-' });
    perms.push(if mode & 0o020 != 0 { 'w' } else { '-' });
    perms.push(if mode & 0o010 != 0 { 'x' } else { '-' });
    // Other
    perms.push(if mode & 0o004 != 0 { 'r' } else { '-' });
    perms.push(if mode & 0o002 != 0 { 'w' } else { '-' });
    perms.push(if mode & 0o001 != 0 { 'x' } else { '-' });
    perms
}

fn human_size(size: u64) -> String {
    const UNITS: &[&str] = &["B", "K", "M", "G", "T", "P"];
    let mut size = size as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{:.0}{}", size, UNITS[unit])
    } else {
        format!("{:.1}{}", size, UNITS[unit])
    }
}

fn format_time(time: SystemTime) -> String {
    let duration = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = duration.as_secs();
    let datetime = chrono::DateTime::<chrono::Local>::from_timestamp(secs as i64, 0).unwrap_or_default();
    datetime.format("%b %d %H:%M").to_string()
}

fn print_help() {
    println!("Usage: {}", USAGE);
    println!();
    println!("List information about the FILEs (the current directory by default).");
    println!();
    println!("  -a, --all                  do not ignore entries starting with .");
    println!("  -A, --almost-all           do not list implied . and ..");
    println!("  -l                         use a long listing format");
    println!("  -h, --human-readable       with -l, print sizes in human readable format");
    println!("  -R, --recursive            list subdirectories recursively");
    println!("  -r, --reverse              reverse order while sorting");
    println!("  -t                         sort by time, newest first");
    println!("  -S                         sort by file size, largest first");
    println!("      --help                 display this help and exit");
    println!("      --version              output version information and exit");
}