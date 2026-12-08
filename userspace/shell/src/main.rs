//! rustos-shell: A modern Rust shell for rustos
//!
//! Features:
//! - Reedline-based line editing (vi/emacs modes)
//! - Built-in commands
//! - Job control
//! - Command history
//! - Tab completion

use std::collections::HashMap;
use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use clap::Parser;
use crossterm::execute;
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use reedline::{DefaultCompleter, DefaultHighlighter, DefaultHinter, DefaultValidator, EditMode, Emacs, Reedline, Signal, Vi};
use tokio::signal::unix::{signal, SignalKind};

mod builtins;
mod completer;
mod history;
mod job_control;
mod parser;
mod prompt;

use builtins::Builtins;
use completer::ShellCompleter;
use history::History;
use job_control::JobControl;
use parser::parse_command;
use prompt::Prompt;

#[derive(Parser, Debug)]
#[command(name = "rsh", version, about = "rustos shell")]
struct Args {
    /// Run command and exit
    #[arg(short = 'c', long = "command")]
    command: Option<String>,

    /// Login shell
    #[arg(short = 'l', long = "login")]
    login: bool,

    /// Interactive mode
    #[arg(short = 'i', long = "interactive")]
    interactive: bool,

    /// No RC file
    #[arg(long = "norc")]
    norc: bool,

    /// No profile
    #[arg(long = "noprofile")]
    noprofile: bool,

    /// POSIX mode
    #[arg(long = "posix")]
    posix: bool,
}

struct Shell {
    builtins: Builtins,
    history: History,
    job_control: JobControl,
    variables: HashMap<String, String>,
    aliases: HashMap<String, String>,
    prompt: Prompt,
    completer: ShellCompleter,
    reedline: Reedline,
    last_exit_code: i32,
    interactive: bool,
}

impl Shell {
    fn new(args: &Args) -> Result<Self> {
        let history = History::new()?;
        let job_control = JobControl::new();
        let prompt = Prompt::new();
        let completer = ShellCompleter::new();
        let builtins = Builtins::new();

        // Load history
        history.load()?;

        // Setup reedline
        let edit_mode = if args.posix { EditMode::Emacs } else { EditMode::Vi };
        let reedline = Reedline::create()
            .with_completer(Arc::new(completer.clone()))
            .with_highlighter(Arc::new(DefaultHighlighter::new()))
            .with_hinter(Arc::new(DefaultHinter::new()))
            .with_validator(Arc::new(DefaultValidator::new()))
            .with_edit_mode(edit_mode);

        let mut variables = HashMap::new();
        variables.insert("PS1".to_string(), "\\u@\\h:\\w\\$ ".to_string());
        variables.insert("PS2".to_string(), "> ".to_string());
        variables.insert("PATH".to_string(), env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string()));
        variables.insert("HOME".to_string(), env::var("HOME").unwrap_or_else(|_| "/".to_string()));
        variables.insert("SHELL".to_string(), "/bin/rsh".to_string());
        variables.insert("USER".to_string(), env::var("USER").unwrap_or_else(|_| "root".to_string()));
        variables.insert("HOSTNAME".to_string(), hostname::get().unwrap_or_default().to_string_lossy().to_string());

        // Load .rshrc if not --norc
        if !args.norc {
            if let Some(home) = dirs::home_dir() {
                let rc_path = home.join(".rshrc");
                if rc_path.exists() {
                    // TODO: source rc file
                }
            }
        }

        Ok(Self {
            builtins,
            history,
            job_control,
            variables,
            aliases: HashMap::new(),
            prompt,
            completer,
            reedline,
            last_exit_code: 0,
            interactive: args.interactive || args.command.is_none(),
        })
    }

    fn run(&mut self, args: Args) -> Result<i32> {
        if let Some(cmd) = args.command {
            return self.execute_command(&cmd);
        }

        if self.interactive {
            self.run_interactive()
        } else {
            self.run_script()
        }
    }

    fn run_interactive(&mut self) -> Result<i32> {
        // Setup terminal
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen)?;

        // Handle SIGINT (Ctrl+C)
        let mut sigint = signal(SignalKind::interrupt())?;
        let mut sigtstp = signal(SignalKind::suspend())?;

        loop {
            let prompt_str = self.prompt.render(&self.variables, self.last_exit_code);
            let sig = self.reedline.read_line(&prompt_str)?;

            match sig {
                Signal::Success(buffer) => {
                    let line = buffer.trim();
                    if line.is_empty() {
                        continue;
                    }

                    // Add to history
                    self.history.add(line.to_string())?;

                    // Execute
                    self.last_exit_code = self.execute_command(line)?;
                }
                Signal::CtrlC => {
                    println!("^C");
                    self.last_exit_code = 130;
                }
                Signal::CtrlD => {
                    println!("exit");
                    break;
                }
            }
        }

        // Cleanup
        disable_raw_mode()?;
        execute!(io::stdout(), LeaveAlternateScreen)?;

        Ok(self.last_exit_code)
    }

    fn run_script(&mut self) -> Result<i32> {
        use std::io::BufRead;
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let line = line?;
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            self.last_exit_code = self.execute_command(line)?;
        }
        Ok(self.last_exit_code)
    }

    fn execute_command(&mut self, input: &str) -> Result<i32> {
        // Expand aliases
        let expanded = self.expand_aliases(input);

        // Parse command
        let (cmd, args, redirects, background) = parse_command(&expanded)?;

        // Check builtins first
        if let Some(builtin) = self.builtins.get(&cmd) {
            return builtin.execute(self, &args);
        }

        // External command
        self.execute_external(&cmd, &args, &redirects, background)
    }

    fn expand_aliases(&self, input: &str) -> String {
        let words: Vec<&str> = input.split_whitespace().collect();
        if words.is_empty() {
            return input.to_string();
        }
        if let Some(alias) = self.aliases.get(words[0]) {
            let mut result = alias.clone();
            if words.len() > 1 {
                result.push(' ');
                result.push_str(&words[1..].join(" "));
            }
            return result;
        }
        input.to_string()
    }

    fn execute_external(&mut self, cmd: &str, args: &[String], redirects: &[Redirect], background: bool) -> Result<i32> {
        // Find command in PATH
        let path = which::which(cmd).context(format!("command not found: {}", cmd))?;

        let mut child = Command::new(&path)
            .args(args)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()?;

        if background {
            let pid = child.id();
            self.job_control.add_job(pid, cmd.to_string(), args.join(" "));
            println!("[1] {}", pid);
            return Ok(0);
        }

        let status = child.wait()?;
        Ok(status.code().unwrap_or(1))
    }
}

#[derive(Debug, Clone)]
struct Redirect {
    fd: i32,
    path: PathBuf,
    append: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let mut shell = Shell::new(&args)?;
    let exit_code = shell.run(args)?;

    std::process::exit(exit_code);
}