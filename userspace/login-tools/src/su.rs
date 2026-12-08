//! su - Switch user

use std::io::{self, Write};
use std::process::Command;
use std::os::unix::process::CommandExt;
use std::env;

use anyhow::{Context, Result};
use clap::Parser;
use nix::unistd::{self, Uid, Gid, setuid, setgid, initgroups};

#[derive(Parser, Debug)]
#[command(name = "su", about = "Switch user")]
pub struct Su {
    /// User to switch to
    #[arg()]
    username: Option<String>,
    
    /// Login shell
    #[arg(short = '-', long = "login")]
    login: bool,
    
    /// Preserve environment
    #[arg(short = 'p', long = "preserve-environment")]
    preserve_env: bool,
    
    /// Shell to use
    #[arg(short = 's', long = "shell")]
    shell: Option<String>,
    
    /// Command to execute
    #[arg(short = 'c', long = "command")]
    command: Option<String>,
}

impl Su {
    pub fn run(&self) -> Result<()> {
        let username = self.username.as_deref().unwrap_or("root");
        
        // Get target user info
        let user_info = self.get_user_info(username)?;
        
        // Check if we need password
        let current_uid = unistd::getuid();
        if current_uid != unistd::ROOT && current_uid != user_info.uid {
            // Need to authenticate
            let password = self.prompt_password(&format!("Password for {}: ", username))?;
            if !verify_password(&password, &user_info.password)? {
                return Err(anyhow::anyhow!("Authentication failed"));
            }
        }
        
        // Setup environment
        self.setup_environment(&user_info)?;
        
        // Change user
        self.change_user(&user_info)?;
        
        // Execute shell or command
        if let Some(cmd) = &self.command {
            self.execute_command(&user_info, cmd)?;
        } else {
            self.execute_shell(&user_info)?;
        }
        
        Ok(())
    }
    
    fn get_user_info(&self, username: &str) -> Result<UserInfo> {
        use std::fs::File;
        use std::io::{BufRead, BufReader};
        
        // Try /etc/passwd
        let passwd_file = File::open("/etc/passwd")?;
        let passwd_reader = BufReader::new(passwd_file);
        
        for line in passwd_reader.lines() {
            let line = line?;
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 7 && parts[0] == username {
                // Get password from shadow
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
    
    fn setup_environment(&self, user_info: &UserInfo) -> Result<()> {
        if self.login || !self.preserve_env {
            env::set_var("USER", &user_info.username);
            env::set_var("LOGNAME", &user_info.username);
            env::set_var("HOME", &user_info.home);
            env::set_var("SHELL", &user_info.shell);
            
            if self.login {
                env::set_var("PATH", "/usr/local/bin:/usr/bin:/bin");
            }
        }
        
        Ok(())
    }
    
    fn change_user(&self, user_info: &UserInfo) -> Result<()> {
        // Set groups
        initgroups(&user_info.username, Gid::from_raw(user_info.gid))?;
        
        // Set gid
        setgid(Gid::from_raw(user_info.gid))?;
        
        // Set uid
        setuid(Uid::from_raw(user_info.uid))?;
        
        // Change to home directory if login
        if self.login {
            env::set_current_dir(&user_info.home)?;
        }
        
        Ok(())
    }
    
    fn execute_shell(&self, user_info: &UserInfo) -> Result<()> {
        let shell = self.shell.as_deref().unwrap_or(&user_info.shell);
        let shell_name = std::path::Path::new(shell)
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
    
    fn execute_command(&self, user_info: &UserInfo, command: &str) -> Result<()> {
        let shell = self.shell.as_deref().unwrap_or(&user_info.shell);
        
        let err = Command::new(shell)
            .arg("-c")
            .arg(command)
            .exec();
        
        Err(anyhow::anyhow!("Failed to execute command: {}", err))
    }
    
    fn prompt_password(&self, prompt: &str) -> Result<String> {
        print!("{}", prompt);
        io::stdout().flush()?;
        
        let termios = nix::sys::termios::tcgetattr(0)?;
        let mut new_termios = termios.clone();
        new_termios.local_flags &= !nix::sys::termios::LocalFlags::ECHO;
        nix::sys::termios::tcsetattr(0, nix::sys::termios::SetArg::TCSANOW, &new_termios)?;
        
        let mut password = String::new();
        io::stdin().read_line(&mut password)?;
        
        nix::sys::termios::tcsetattr(0, nix::sys::termios::SetArg::TCSANOW, &termios)?;
        println!();
        
        Ok(password.trim().to_string())
    }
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