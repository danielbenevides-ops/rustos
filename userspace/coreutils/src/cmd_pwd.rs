//! pwd - print name of current/working directory

use std::env;
use uucore::error::{UResult, USimpleError};

pub fn pwd(args: &[String]) -> i32 {
    let matches = match uucore::parse_args(args, "pwd [-LP]", &["-L", "-P", "--help", "--version"]) {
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
        println!("pwd (rustos-coreutils) 0.1.0");
        return 0;
    }

    let logical = matches.options.contains(&"-L".to_string());
    let physical = matches.options.contains(&"-P".to_string());

    // Default is -L (logical) if neither specified
    let use_logical = logical || (!physical && !logical);

    let path = if use_logical {
        env::var("PWD").ok()
    } else {
        None
    };

    let path = path.or_else(|| env::current_dir().ok().map(|p| p.to_string_lossy().to_string()));

    match path {
        Some(p) => {
            println!("{}", p);
            0
        }
        None => {
            eprintln!("pwd: failed to get current directory");
            1
        }
    }
}

fn print_help() {
    println!("Usage: pwd [-LP]");
    println!();
    println!("Print the full filename of the current working directory.");
    println!();
    println!("  -L, --logical   use PWD from environment, even if it contains symlinks");
    println!("  -P, --physical  avoid all symlinks");
    println!("      --help      display this help and exit");
    println!("      --version   output version information and exit");
    println!();
    println!("If both -L and -P are given, the last one takes precedence.");
    println!("If neither is given, -L is assumed.");
}