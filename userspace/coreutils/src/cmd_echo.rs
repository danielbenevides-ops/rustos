//! echo - display a line of text

use uucore::error::{UResult, USimpleError};
use uucore::format_usage;

const USAGE: &str = "echo [OPTION]... [STRING]...";

pub fn echo(args: &[String]) -> i32 {
    let matches = match uucore::parse_args(args, USAGE, &["-n", "-e", "-E", "--help", "--version"]) {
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
        println!("echo (rustos-coreutils) 0.1.0");
        return 0;
    }

    let no_newline = matches.options.contains(&"-n".to_string());
    let enable_escape = matches.options.contains(&"-e".to_string());
    let disable_escape = matches.options.contains(&"-E".to_string());

    let interpret_escapes = enable_escape || (!disable_escape && cfg!(target_os = "linux"));

    let strings = &matches.free;
    let mut first = true;

    for s in strings {
        if !first {
            print!(" ");
        }
        first = false;

        if interpret_escapes {
            print_escaped(s);
        } else {
            print!("{}", s);
        }
    }

    if !no_newline {
        println!();
    }

    0
}

fn print_escaped(s: &str) {
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                match next {
                    'a' => { print!("\x07"); chars.next(); }
                    'b' => { print!("\x08"); chars.next(); }
                    'c' => { print!("\x00"); return; } // \c stops output
                    'e' => { print!("\x1b"); chars.next(); }
                    'f' => { print!("\x0c"); chars.next(); }
                    'n' => { print!("\n"); chars.next(); }
                    'r' => { print!("\r"); chars.next(); }
                    't' => { print!("\t"); chars.next(); }
                    'v' => { print!("\x0b"); chars.next(); }
                    '\\' => { print!("\\"); chars.next(); }
                    '0' => {
                        chars.next();
                        let mut octal = String::new();
                        for _ in 0..3 {
                            if let Some(&d @ '0'..='7') = chars.peek() {
                                octal.push(d);
                                chars.next();
                            } else {
                                break;
                            }
                        }
                        if let Ok(val) = u8::from_str_radix(&octal, 8) {
                            print!("{}", val as char);
                        } else {
                            print!("\\0{}", octal);
                        }
                    }
                    'x' => {
                        chars.next();
                        let mut hex = String::new();
                        for _ in 0..2 {
                            if let Some(&d @ ('0'..='9' | 'a'..='f' | 'A'..='F')) = chars.peek() {
                                hex.push(d);
                                chars.next();
                            } else {
                                break;
                            }
                        }
                        if let Ok(val) = u8::from_str_radix(&hex, 16) {
                            print!("{}", val as char);
                        } else {
                            print!("\\x{}", hex);
                        }
                    }
                    _ => print!("\\{}", next),
                }
            } else {
                print!("\\");
            }
        } else {
            print!("{}", c);
        }
    }
}

fn print_help() {
    println!("Usage: {}", USAGE);
    println!();
    println!("Echo the STRING(s) to standard output.");
    println!();
    println!("  -n     do not output the trailing newline");
    println!("  -e     enable interpretation of backslash escapes");
    println!("  -E     disable interpretation of backslash escapes (default)");
    println!("      --help     display this help and exit");
    println!("      --version  output version information and exit");
    println!();
    println!("If -e is in effect, the following sequences are recognized:");
    println!("  \\\\     backslash");
    println!("  \\a     alert (BEL)");
    println!("  \\b     backspace");
    println!("  \\c     produce no further output");
    println!("  \\e     escape");
    println!("  \\f     form feed");
    println!("  \\n     new line");
    println!("  \\r     carriage return");
    println!("  \\t     horizontal tab");
    println!("  \\v     vertical tab");
    println!("  \\0NNN  byte with octal value NNN (1 to 3 digits)");
    println!("  \\xHH   byte with hexadecimal value HH (1 to 2 digits)");
}