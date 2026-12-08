//! Built-in shell commands

use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};
use anyhow::Result;

pub struct Builtins {
    commands: HashMap<String, BuiltinFn>,
}

type BuiltinFn = fn(&mut ShellState, &[String]) -> Result<i32>;

struct ShellState {
    variables: HashMap<String, String>,
    aliases: HashMap<String, String>,
    last_exit_code: i32,
}

impl Builtins {
    pub fn new() -> Self {
        let mut commands = HashMap::new();
        
        // Shell control
        commands.insert("exit".to_string(), builtin_exit as BuiltinFn);
        commands.insert("logout".to_string(), builtin_logout as BuiltinFn);
        
        // Directory navigation
        commands.insert("cd".to_string(), builtin_cd as BuiltinFn);
        commands.insert("pwd".to_string(), builtin_pwd as BuiltinFn);
        commands.insert("pushd".to_string(), builtin_pushd as BuiltinFn);
        commands.insert("popd".to_string(), builtin_popd as BuiltinFn);
        commands.insert("dirs".to_string(), builtin_dirs as BuiltinFn);
        
        // Environment
        commands.insert("export".to_string(), builtin_export as BuiltinFn);
        commands.insert("unset".to_string(), builtin_unset as BuiltinFn);
        commands.insert("set".to_string(), builtin_set as BuiltinFn);
        commands.insert("env".to_string(), builtin_env as BuiltinFn);
        
        // Aliases
        commands.insert("alias".to_string(), builtin_alias as BuiltinFn);
        commands.insert("unalias".to_string(), builtin_unalias as BuiltinFn);
        
        // Job control
        commands.insert("jobs".to_string(), builtin_jobs as BuiltinFn);
        commands.insert("fg".to_string(), builtin_fg as BuiltinFn);
        commands.insert("bg".to_string(), builtin_bg as BuiltinFn);
        commands.insert("kill".to_string(), builtin_kill as BuiltinFn);
        commands.insert("wait".to_string(), builtin_wait as BuiltinFn);
        
        // History
        commands.insert("history".to_string(), builtin_history as BuiltinFn);
        commands.insert("fc".to_string(), builtin_fc as BuiltinFn);
        
        // Help
        commands.insert("help".to_string(), builtin_help as BuiltinFn);
        commands.insert("type".to_string(), builtin_type as BuiltinFn);
        commands.insert("command".to_string(), builtin_command as BuiltinFn);
        commands.insert("builtin".to_string(), builtin_builtin as BuiltinFn);
        
        // Other
        commands.insert("echo".to_string(), builtin_echo as BuiltinFn);
        commands.insert("printf".to_string(), builtin_printf as BuiltinFn);
        commands.insert("true".to_string(), builtin_true as BuiltinFn);
        commands.insert("false".to_string(), builtin_false as BuiltinFn);
        commands.insert(":".to_string(), builtin_colon as BuiltinFn);
        commands.insert(".".to_string(), builtin_source as BuiltinFn);
        commands.insert("source".to_string(), builtin_source as BuiltinFn);
        commands.insert("exec".to_string(), builtin_exec as BuiltinFn);
        commands.insert("eval".to_string(), builtin_eval as BuiltinFn);
        commands.insert("shift".to_string(), builtin_shift as BuiltinFn);
        commands.insert("read".to_string(), builtin_read as BuiltinFn);
        commands.insert("declare".to_string(), builtin_declare as BuiltinFn);
        commands.insert("local".to_string(), builtin_local as BuiltinFn);
        commands.insert("readonly".to_string(), builtin_readonly as BuiltinFn);
        commands.insert("trap".to_string(), builtin_trap as BuiltinFn);
        commands.insert("ulimit".to_string(), builtin_ulimit as BuiltinFn);
        commands.insert("umask".to_string(), builtin_umask as BuiltinFn);
        commands.insert("times".to_string(), builtin_times as BuiltinFn);
        
        Self { commands }
    }
    
    pub fn get(&self, name: &str) -> Option<BuiltinFn> {
        self.commands.get(name).copied()
    }
    
    pub fn list(&self) -> Vec<&str> {
        self.commands.keys().map(|s| s.as_str()).collect()
    }
}

impl BuiltinFn {
    pub fn execute(&self, shell: &mut Shell, args: &[String]) -> Result<i32> {
        let mut state = ShellState {
            variables: shell.variables.clone(),
            aliases: shell.aliases.clone(),
            last_exit_code: shell.last_exit_code,
        };
        
        let result = self(&mut state, args);
        
        shell.variables = state.variables;
        shell.aliases = state.aliases;
        shell.last_exit_code = state.last_exit_code;
        
        result
    }
}

// Builtin implementations
fn builtin_exit(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    let code = if args.len() > 1 {
        args[1].parse().unwrap_or(1)
    } else {
        shell.last_exit_code
    };
    std::process::exit(code);
}

fn builtin_logout(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    builtin_exit(_shell, _args)
}

fn builtin_cd(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    let target = if args.len() > 1 {
        &args[1]
    } else {
        shell.variables.get("HOME").map(|s| s.as_str()).unwrap_or("/")
    };
    
    let target = if target == "-" {
        shell.variables.get("OLDPWD").map(|s| s.as_str()).unwrap_or("/")
    } else {
        target
    };
    
    let path = Path::new(target);
    let new_pwd = env::current_dir()?.join(path).canonicalize()?;
    
    env::set_current_dir(&new_pwd)?;
    
    shell.variables.insert("OLDPWD".to_string(), 
        shell.variables.get("PWD").cloned().unwrap_or_default());
    shell.variables.insert("PWD".to_string(), new_pwd.to_string_lossy().to_string());
    
    if target == "-" {
        println!("{}", shell.variables.get("PWD").unwrap());
    }
    
    Ok(0)
}

fn builtin_pwd(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    let logical = args.iter().any(|a| a == "-L");
    let physical = args.iter().any(|a| a == "-P");
    
    let pwd = if physical {
        env::current_dir()?.to_string_lossy().to_string()
    } else {
        shell.variables.get("PWD").cloned().unwrap_or_else(|| 
            env::current_dir().unwrap().to_string_lossy().to_string())
    };
    
    println!("{}", pwd);
    Ok(0)
}

fn builtin_pushd(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Implement directory stack
    Ok(0)
}

fn builtin_popd(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Implement directory stack
    Ok(0)
}

fn builtin_dirs(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Implement directory stack
    Ok(0)
}

fn builtin_export(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    if args.len() <= 1 {
        // Print all exported variables
        for (k, v) in &shell.variables {
            println!("export {}={}", k, v);
        }
        return Ok(0);
    }
    
    for arg in &args[1..] {
        if let Some(eq_pos) = arg.find('=') {
            let key = &arg[..eq_pos];
            let value = &arg[eq_pos+1..];
            shell.variables.insert(key.to_string(), value.to_string());
            env::set_var(key, value);
        } else {
            // Mark as exported (in real shell, this affects child processes)
            env::set_var(arg, shell.variables.get(arg).unwrap_or(&String::new()));
        }
    }
    Ok(0)
}

fn builtin_unset(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    for arg in &args[1..] {
        shell.variables.remove(arg);
        env::remove_var(arg);
    }
    Ok(0)
}

fn builtin_set(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    if args.len() <= 1 {
        for (k, v) in &shell.variables {
            println!("{}={}", k, v);
        }
        return Ok(0);
    }
    
    // Handle set options like -x, +x, -e, +e, etc.
    // For now, just set variables
    for arg in &args[1..] {
        if let Some(eq_pos) = arg.find('=') {
            let key = &arg[..eq_pos];
            let value = &arg[eq_pos+1..];
            shell.variables.insert(key.to_string(), value.to_string());
        }
    }
    Ok(0)
}

fn builtin_env(_shell: &mut ShellState, args: &[String]) -> Result<i32> {
    if args.len() > 1 {
        // env [OPTION]... [-] [NAME=VALUE]... [COMMAND [ARG]...]
        // For simplicity, just print environment
    }
    for (k, v) in env::vars() {
        println!("{}={}", k, v);
    }
    Ok(0)
}

fn builtin_alias(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    if args.len() <= 1 {
        for (k, v) in &shell.aliases {
            println!("alias {}='{}'", k, v);
        }
        return Ok(0);
    }
    
    for arg in &args[1..] {
        if let Some(eq_pos) = arg.find('=') {
            let key = &arg[..eq_pos];
            let value = &arg[eq_pos+1..].trim_matches('\'').trim_matches('"');
            shell.aliases.insert(key.to_string(), value.to_string());
        } else if let Some(value) = shell.aliases.get(arg) {
            println!("alias {}='{}'", arg, value);
        }
    }
    Ok(0)
}

fn builtin_unalias(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    for arg in &args[1..] {
        shell.aliases.remove(arg);
    }
    Ok(0)
}

fn builtin_jobs(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Implement job control
    Ok(0)
}

fn builtin_fg(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Implement job control
    Ok(0)
}

fn builtin_bg(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Implement job control
    Ok(0)
}

fn builtin_kill(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Implement kill
    Ok(0)
}

fn builtin_wait(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Implement wait
    Ok(0)
}

fn builtin_history(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Implement history
    Ok(0)
}

fn builtin_fc(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Implement fc (fix command)
    Ok(0)
}

fn builtin_help(_shell: &mut ShellState, args: &[String]) -> Result<i32> {
    if args.len() > 1 {
        println!("Help for '{}' not implemented yet", args[1]);
    } else {
        println!("rustos-shell (rsh) - A modern Rust shell");
        println!("Built-in commands:");
        println!("  cd, pwd, pushd, popd, dirs");
        println!("  export, unset, set, env");
        println!("  alias, unalias");
        println!("  jobs, fg, bg, kill, wait");
        println!("  history, fc");
        println!("  help, type, command, builtin");
        println!("  echo, printf, true, false, :");
        println!("  ., source, exec, eval");
        println!("  shift, read, declare, local, readonly");
        println!("  trap, ulimit, umask, times");
        println!("  exit, logout");
    }
    Ok(0)
}

fn builtin_type(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    for arg in &args[1..] {
        if shell.aliases.contains_key(arg) {
            println!("{} is an alias", arg);
        } else if shell.variables.contains_key(arg) {
            println!("{} is a variable", arg);
        } else if which::which(arg).is_ok() {
            println!("{} is a command", arg);
        } else {
            println!("{}: not found", arg);
        }
    }
    Ok(0)
}

fn builtin_command(_shell: &mut ShellState, args: &[String]) -> Result<i32> {
    // command [-pVv] command [arg ...]
    if args.len() < 2 {
        return Ok(0);
    }
    
    let cmd = &args[1];
    let cmd_args = &args[2..];
    
    // Execute external command, bypassing builtins
    let mut child = std::process::Command::new(cmd)
        .args(cmd_args)
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .spawn()?;
    
    let status = child.wait()?;
    Ok(status.code().unwrap_or(1))
}

fn builtin_builtin(_shell: &mut ShellState, args: &[String]) -> Result<i32> {
    // builtin [shell-builtin [arg ...]]
    if args.len() < 2 {
        return Ok(0);
    }
    
    // Execute builtin command
    println!("builtin: not fully implemented");
    Ok(0)
}

fn builtin_echo(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    let mut no_newline = false;
    let mut enable_escape = false;
    let mut disable_escape = false;
    let mut strings = Vec::new();
    
    for arg in &args[1..] {
        match arg.as_str() {
            "-n" => no_newline = true,
            "-e" => enable_escape = true,
            "-E" => disable_escape = true,
            _ => strings.push(arg.as_str()),
        }
    }
    
    let interpret = enable_escape || (!disable_escape && true); // default to enable on Linux
    
    for (i, s) in strings.iter().enumerate() {
        if i > 0 {
            print!(" ");
        }
        if interpret {
            print_escaped(s);
        } else {
            print!("{}", s);
        }
    }
    
    if !no_newline {
        println!();
    }
    
    Ok(0)
}

fn print_escaped(s: &str) {
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                match next {
                    'a' => { print!("\x07"); chars.next(); }
                    'b' => { print!("\x08"); chars.next(); }
                    'c' => { print!("\x00"); return; }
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
                            } else { break; }
                        }
                        if let Ok(val) = u8::from_str_radix(&octal, 8) {
                            print!("{}", val as char);
                        }
                    }
                    'x' => {
                        chars.next();
                        let mut hex = String::new();
                        for _ in 0..2 {
                            if let Some(&d @ ('0'..='9' | 'a'..='f' | 'A'..='F')) = chars.peek() {
                                hex.push(d);
                                chars.next();
                            } else { break; }
                        }
                        if let Ok(val) = u8::from_str_radix(&hex, 16) {
                            print!("{}", val as char);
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

fn builtin_printf(_shell: &mut ShellState, args: &[String]) -> Result<i32> {
    if args.len() < 2 {
        eprintln!("printf: usage: printf format [arguments...]");
        return Ok(1);
    }
    
    let format = &args[1];
    let values = &args[2..];
    
    // Simple printf implementation
    let mut result = String::new();
    let mut fmt_chars = format.chars().peekable();
    let mut arg_index = 0;
    
    while let Some(c) = fmt_chars.next() {
        if c == '%' {
            if let Some(&next) = fmt_chars.peek() {
                match next {
                    's' => {
                        fmt_chars.next();
                        if arg_index < values.len() {
                            result.push_str(&values[arg_index]);
                            arg_index += 1;
                        }
                    }
                    'd' | 'i' => {
                        fmt_chars.next();
                        if arg_index < values.len() {
                            result.push_str(&values[arg_index]);
                            arg_index += 1;
                        }
                    }
                    'c' => {
                        fmt_chars.next();
                        if arg_index < values.len() && !values[arg_index].is_empty() {
                            result.push(values[arg_index].chars().next().unwrap());
                            arg_index += 1;
                        }
                    }
                    '%' => {
                        fmt_chars.next();
                        result.push('%');
                    }
                    _ => {
                        result.push('%');
                        result.push(next);
                        fmt_chars.next();
                    }
                }
            } else {
                result.push('%');
            }
        } else if c == '\\' {
            if let Some(&next) = fmt_chars.peek() {
                match next {
                    'n' => { result.push('\n'); fmt_chars.next(); }
                    't' => { result.push('\t'); fmt_chars.next(); }
                    'r' => { result.push('\r'); fmt_chars.next(); }
                    '\\' => { result.push('\\'); fmt_chars.next(); }
                    _ => { result.push(c); }
                }
            } else {
                result.push(c);
            }
        } else {
            result.push(c);
        }
    }
    
    print!("{}", result);
    Ok(0)
}

fn builtin_true(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    Ok(0)
}

fn builtin_false(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    Ok(1)
}

fn builtin_colon(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    Ok(0)
}

fn builtin_source(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    if args.len() < 2 {
        eprintln!("source: usage: source filename [arguments]");
        return Ok(1);
    }
    
    let path = Path::new(&args[1]);
    let content = std::fs::read_to_string(path)?;
    
    // Parse and execute each line
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // TODO: Execute line in current shell context
    }
    
    Ok(0)
}

fn builtin_exec(shell: &mut ShellState, args: &[String]) -> Result<i32> {
    if args.len() < 2 {
        return Ok(0);
    }
    
    let cmd = &args[1];
    let cmd_args = &args[2..];
    
    // Replace current process
    let err = std::process::Command::new(cmd)
        .args(cmd_args)
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .exec();
    
    Err(err.into())
}

fn builtin_eval(_shell: &mut ShellState, args: &[String]) -> Result<i32> {
    if args.len() < 2 {
        return Ok(0);
    }
    
    let script = args[1..].join(" ");
    // TODO: Parse and evaluate
    println!("eval: not implemented");
    Ok(0)
}

fn builtin_shift(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Shift positional parameters
    Ok(0)
}

fn builtin_read(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Read from stdin
    Ok(0)
}

fn builtin_declare(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Declare variables with attributes
    Ok(0)
}

fn builtin_local(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Local variables in functions
    Ok(0)
}

fn builtin_readonly(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Readonly variables
    Ok(0)
}

fn builtin_trap(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Trap signals
    Ok(0)
}

fn builtin_ulimit(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Resource limits
    Ok(0)
}

fn builtin_umask(_shell: &mut ShellState, args: &[String]) -> Result<i32> {
    if args.len() > 1 {
        if let Ok(mode) = u32::from_str_radix(&args[1], 8) {
            // Set umask
            unsafe { libc::umask(mode); }
        }
    } else {
        // Show current umask
        let mask = unsafe { libc::umask(0) };
        unsafe { libc::umask(mask); }
        println!("{:04o}", mask);
    }
    Ok(0)
}

fn builtin_times(_shell: &mut ShellState, _args: &[String]) -> Result<i32> {
    // TODO: Print process times
    Ok(0)
}