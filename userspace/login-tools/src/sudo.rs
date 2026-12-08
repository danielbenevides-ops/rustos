//! sudo - Execute command as another user

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::Parser;
use nix::unistd::{self, Uid, Gid, setuid, setgid, initgroups};

#[derive(Parser, Debug)]
#[command(name = "sudo", about = "Execute command as another user")]
pub struct Sudo {
    /// User to run as
    #[arg(short = 'u', long = "user")]
    user: Option<String>,
    
    /// Group to run as
    #[arg(short = 'g', long = "group")]
    group: Option<String>,
    
    /// Login shell
    #[arg(short = 'i', long = "login")]
    login: bool,
    
    /// Preserve environment
    #[arg(short = 'E', long = "preserve-env")]
    preserve_env: bool,
    
    /// Run shell
    #[arg(short = 's', long = "shell")]
    shell: bool,
    
    /// Command to run
    #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
    command: Vec<String>,
}

impl Sudo {
    pub fn run(&self) -> Result<()> {
        // Parse sudoers
        let sudoers = self.parse_sudoers()?;
        
        // Check if current user can run command as target user
        let current_user = std::env::var("USER").unwrap_or_else(|_| "unknown".to_string());
        let current_uid = unistd::getuid();
        
        let target_user = self.user.as_deref().unwrap_or("root");
        let target_info = self.get_user_info(target_user)?;
        
        // Check sudoers
        if !self.check_permission(&sudoers, &current_user, current_uid, target_user, &self.command)? {
            return Err(anyhow::anyhow!("Permission denied"));
        }
        
        // Authenticate if needed
        if !self.authenticate(&current_user, &sudoers)? {
            return Err(anyhow::anyhow!("Authentication failed"));
        }
        
        // Setup environment
        self.setup_environment(&target_info)?;
        
        // Change user
        self.change_user(&target_info)?;
        
        // Execute command
        if self.shell || self.command.is_empty() {
            self.execute_shell(&target_info)?;
        } else {
            self.execute_command(&target_info)?;
        }
        
        Ok(())
    }
    
    fn parse_sudoers(&self) -> Result<Vec<SudoRule>> {
        let mut rules = Vec::new();
        
        // Try /etc/sudoers
        if let Ok(file) = File::open("/etc/sudoers") {
            let reader = BufReader::new(file);
            for line in reader.lines() {
                let line = line?;
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some(rule) = self.parse_sudoers_line(line) {
                    rules.push(rule);
                }
            }
        }
        
        // Try /etc/sudoers.d/*
        if let Ok(entries) = std::fs::read_dir("/etc/sudoers.d") {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Ok(file) = File::open(&path) {
                        let reader = BufReader::new(file);
                        for line in reader.lines() {
                            let line = line?;
                            let line = line.trim();
                            if line.is_empty() || line.starts_with('#') {
                                continue;
                            }
                            if let Some(rule) = self.parse_sudoers_line(line) {
                                rules.push(rule);
                            }
                        }
                    }
                }
            }
        }
        
        Ok(rules)
    }
    
    fn parse_sudoers_line(&self, line: &str) -> Option<SudoRule> {
        // Format: user host = (runas) commands
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            return None;
        }
        
        let user_spec = parts[0];
        let host_spec = parts[1];
        
        if parts[2] != "=" {
            return None;
        }
        
        // Find runas spec in parentheses
        let mut runas_start = None;
        let mut runas_end = None;
        for (i, part) in parts.iter().enumerate().skip(3) {
            if part.starts_with('(') {
                runas_start = Some(i + 3);
            }
            if part.ends_with(')') {
                runas_end = Some(i + 3);
                break;
            }
        }
        
        let runas = if let (Some(start), Some(end)) = (runas_start, runas_end) {
            parts[start..=end].join(" ").trim_matches(|c| c == '(' || c == ')').to_string()
        } else {
            "root".to_string()
        };
        
        let commands = if let Some(end) = runas_end {
            parts[end + 1..].join(" ")
        } else {
            parts[3..].join(" ")
        };
        
        Some(SudoRule {
            users: user_spec.split(',').map(|s| s.trim().to_string()).collect(),
            hosts: host_spec.split(',').map(|s| s.trim().to_string()).collect(),
            runas_users: runas.split(',').map(|s| s.trim().to_string()).collect(),
            commands: commands.split(',').map(|s| s.trim().to_string()).collect(),
            nopasswd: line.contains("NOPASSWD"),
        })
    }
    
    fn check_permission(
        &self,
        rules: &[SudoRule],
        current_user: &str,
        current_uid: Uid,
        target_user: &str,
        command: &[String],
    ) -> Result<bool> {
        // Root can do anything
        if current_uid == unistd::ROOT {
            return Ok(true);
        }
        
        let cmd_str = command.join(" ");
        
        for rule in rules {
            // Check user
            let user_match = rule.users.iter().any(|u| {
                u == "ALL" || u == current_user || 
                u.starts_with('%') && self.user_in_group(current_user, &u[1..])
            });
            
            if !user_match {
                continue;
            }
            
            // Check runas
            let runas_match = rule.runas_users.iter().any(|u| u == "ALL" || u == target_user);
            if !runas_match {
                continue;
            }
            
            // Check command
            let cmd_match = rule.commands.iter().any(|c| {
                c == "ALL" || cmd_str.starts_with(c) || self.match_command(&cmd_str, c)
            });
            
            if cmd_match {
                return Ok(true);
            }
        }
        
        Ok(false)
    }
    
    fn user_in_group(&self, user: &str, group: &str) -> bool {
        use std::fs::File;
        use std::io::{BufRead, BufReader};
        
        if let Ok(file) = File::open("/etc/group") {
            let reader = BufReader::new(file);
            for line in reader.lines().flatten() {
                let parts: Vec<&str> = line.split(':').collect();
                if parts.len() >= 4 && parts[0] == group {
                    let members = parts[3].split(',');
                    return members.any(|m| m == user);
                }
            }
        }
        false
    }
    
    fn match_command(&self, cmd: &str, pattern: &str) -> bool {
        // Simple glob matching
        if pattern.contains('*') {
            let regex = pattern.replace('*', ".*");
            regex::Regex::new(&format!("^{}$", regex)).map(|re| re.is_match(cmd)).unwrap_or(false)
        } else {
            cmd.starts_with(pattern)
        }
    }
    
    fn authenticate(&self, current_user: &str, rules: &[SudoRule]) -> Result<bool> {
        // Check if any matching rule has NOPASSWD
        let current_uid = unistd::getuid();
        if current_uid == unistd::ROOT {
            return Ok(true);
        }
        
        let cmd_str = self.command.join(" ");
        let target_user = self.user.as_deref().unwrap_or("root");
        
        for rule in rules {
            let user_match = rule.users.iter().any(|u| {
                u == "ALL" || u == current_user || 
                u.starts_with('%') && self.user_in_group(current_user, &u[1..])
            });
            
            if !user_match {
                continue;
            }
            
            let runas_match = rule.runas_users.iter().any(|u| u == "ALL" || u == target_user);
            if !runas_match {
                continue;
            }
            
            let cmd_match = rule.commands.iter().any(|c| {
                c == "ALL" || cmd_str.starts_with(c) || self.match_command(&cmd_str, c)
            });
            
            if cmd_match && rule.nopasswd {
                return Ok(true);
            }
        }
        
        // Need password
        self.prompt_password(&format!("[sudo] password for {}: ", current_user))
    }
    
    fn prompt_password(&self, prompt: &str) -> Result<bool> {
        print!("{}", prompt);
        std::io::stdout().flush()?;
        
        let termios = nix::sys::termios::tcgetattr(0)?;
        let mut new_termios = termios.clone();
        new_termios.local_flags &= !nix::sys::termios::LocalFlags::ECHO;
        nix::sys::termios::tcsetattr(0, nix::sys::termios::SetArg::TCSANOW, &new_termios)?;
        
        let mut password = String::new();
        std::io::stdin().read_line(&mut password)?;
        
        nix::sys::termios::tcsetattr(0, nix::sys::termios::SetArg::TCSANOW, &termios)?;
        println!();
        
        let password = password.trim();
        
        // Verify against user's password
        let user_info = self.get_user_info(current_user)?;
        verify_password(password, &user_info.password)
    }
    
    fn get_user_info(&self, username: &str) -> Result<UserInfo> {
        use std::fs::File;
        use std::io::{BufRead, BufReader};
        
        let passwd_file = File::open("/etc/passwd")?;
        let passwd_reader = BufReader::new(passwd_file);
        
        for line in passwd_reader.lines() {
            let line = line?;
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 7 && parts[0] == username {
                let password = self.get_shadow_password(username)?;
                return Ok(UserInfo {
                    username: parts[0].to_string(),
                    password,
                    uid: parts[2].parse()?,
                    gid: parts[3].parse()?,
                    gecos: parts[4].to_string(),
                    home: parts[5].to_string(),
                    shell: parts[6].to_string(),
                });
            }
        }
        
        Err(anyhow::anyhow!("User not found"))
    }
    
    fn get_shadow_password(&self, username: &str) -> Result<String> {
        use std::fs::File;
        use std::io::{BufRead, BufReader};
        
        let shadow_file = File::open("/etc/shadow")?;
        let shadow_reader = BufReader::new(shadow_file);
        
        for line in shadow_reader.lines() {
            let line = line?;
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 && parts[0] == username {
                return Ok(parts[1].to_string());
            }
        }
        
        Ok(String::new())
    }
    
    fn setup_environment(&self, target_info: &UserInfo) -> Result<()> {
        if self.login || !self.preserve_env {
            std::env::set_var("USER", &target_info.username);
            std::env::set_var("LOGNAME", &target_info.username);
            std::env::set_var("HOME", &target_info.home);
            std::env::set_var("SHELL", &target_info.shell);
            
            if self.login {
                std::env::set_var("PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin");
            }
        }
        
        // Set SUDO_* variables
        std::env::set_var("SUDO_COMMAND", self.command.join(" "));
        std::env::set_var("SUDO_USER", std::env::var("USER").unwrap_or_default());
        std::env::set_var("SUDO_UID", std::env::var("UID").unwrap_or_default());
        std::env::set_var("SUDO_GID", std::env::var("GID").unwrap_or_default());
        
        Ok(())
    }
    
    fn change_user(&self, target_info: &UserInfo) -> Result<()> {
        initgroups(&target_info.username, Gid::from_raw(target_info.gid))?;
        setgid(Gid::from_raw(target_info.gid))?;
        setuid(Uid::from_raw(target_info.uid))?;
        
        if self.login {
            std::env::set_current_dir(&target_info.home)?;
        }
        
        Ok(())
    }
    
    fn execute_shell(&self, target_info: &UserInfo) -> Result<()> {
        let shell = &target_info.shell;
        let shell_name = Path::new(shell)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("sh");
        
        let login_shell = if self.login {
            format!("-{}", shell_name)
        } else {
            shell_name.to_string()
        };
        
        let err = Command::new(shell)
            .arg(&login_shell)
            .exec();
        
        Err(anyhow::anyhow!("Failed to execute shell: {}", err))
    }
    
    fn execute_command(&self, target_info: &UserInfo) -> Result<()> {
        if self.command.is_empty() {
            return self.execute_shell(target_info);
        }
        
        let err = Command::new(&self.command[0])
            .args(&self.command[1..])
            .exec();
        
        Err(anyhow::anyhow!("Failed to execute command: {}", err))
    }
}

#[derive(Debug)]
struct SudoRule {
    users: Vec<String>,
    hosts: Vec<String>,
    runas_users: Vec<String>,
    commands: Vec<String>,
    nopasswd: bool,
}

#[derive(Debug)]
struct UserInfo {
    username: String,
    password: String,
    uid: u32,
    gid: u32,
    gecos: String,
    home: String,
    shell: String,
}

fn verify_password(password: &str, hash: &str) -> Result<bool> {
    if hash.is_empty() || hash == "!" || hash == "*" || hash.starts_with('!') {
        return Ok(false);
    }
    
    if hash.starts_with('$') {
        let parts: Vec<&str> = hash.split('$').collect();
        if parts.len() >= 4 {
            let id = parts[1];
            let salt = parts[2];
            let expected_hash = parts[3];
            
            let computed = match id {
                "6" => {
                    use sha2::{Sha512, Digest};
                    let mut hasher = Sha512::new();
                    hasher.update(password.as_bytes());
                    hasher.update(salt.as_bytes());
                    for _ in 0..5000 {
                        let mut h = Sha512::new();
                        h.update(hasher.clone().finalize());
                        h.update(password.as_bytes());
                        hasher = h;
                    }
                    base64::encode(hasher.finalize())
                }
                _ => return Ok(false),
            };
            
            return Ok(computed == expected_hash);
        }
    }
    
    Ok(false)
}