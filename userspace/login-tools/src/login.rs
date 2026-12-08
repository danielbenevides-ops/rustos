//! login - User login program

use std::io::{self, Write};
use std::process::{Command, Stdio};
use std::os::unix::process::CommandExt;

use anyhow::{Context, Result};
use clap::Parser;
use nix::unistd::{self, Uid, Gid, setuid, setgid, initgroups};
use nix::sys::signal::{self, Signal};
use rustix::process::{Pid, execvp};
use std::ffi::CString;
use std::env;

#[derive(Parser, Debug)]
#[command(name = "login", about = "User login")]
pub struct Login {
    /// Username to log in as
    #[arg(short = 'p', long = "preserve-environment")]
    preserve_env: bool,
    
    /// Host name
    #[arg(short = 'h', long = "host")]
    host: Option<String>,
    
    /// Username
    #[arg()]
    username: Option<String>,
}

impl Login {
    pub fn run(&self) -> Result<()> {
        // Get username
        let username = if let Some(u) = &self.username {
            u.clone()
        } else {
            self.prompt_username()?
        };
        
        // Get password
        let password = self.prompt_password()?;
        
        // Authenticate
        let user_info = self.authenticate(&username, &password)?;
        
        // Setup environment
        self.setup_environment(&user_info, &username)?;
        
        // Change to user
        self.change_user(&user_info)?;
        
        // Execute shell
        self.execute_shell(&user_info)?;
        
        Ok(())
    }
    
    fn prompt_username(&self) -> Result<String> {
        print!("login: ");
        io::stdout().flush()?;
        
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        
        Ok(input.trim().to_string())
    }
    
    fn prompt_password(&self) -> Result<String> {
        // Disable echo
        let termios = nix::sys::termios::tcgetattr(0)?;
        let mut new_termios = termios.clone();
        new_termios.local_flags &= !nix::sys::termios::LocalFlags::ECHO;
        nix::sys::termios::tcsetattr(0, nix::sys::termios::SetArg::TCSANOW, &new_termios)?;
        
        print!("Password: ");
        io::stdout().flush()?;
        
        let mut password = String::new();
        io::stdin().read_line(&mut password)?;
        
        // Restore terminal
        nix::sys::termios::tcsetattr(0, nix::sys::termios::SetArg::TCSANOW, &termios)?;
        println!();
        
        Ok(password.trim().to_string())
    }
    
    fn authenticate(&self, username: &str, password: &str) -> Result<UserInfo> {
        // Try PAM first
        #[cfg(feature = "pam")]
        {
            if let Ok(user_info) = self.authenticate_pam(username, password) {
                return Ok(user_info);
            }
        }
        
        // Fallback to /etc/shadow
        self.authenticate_shadow(username, password)
    }
    
    #[cfg(feature = "pam")]
    fn authenticate_pam(&self, username: &str, password: &str) -> Result<UserInfo> {
        use pam::Authenticator;
        
        let mut auth = Authenticator::with_password("login")?;
        auth.get_user().map_err(|_| anyhow::anyhow!("PAM: get_user failed"))?;
        auth.set_credentials(username, password);
        auth.authenticate().map_err(|_| anyhow::anyhow!("PAM: authentication failed"))?;
        auth.open_session().map_err(|_| anyhow::anyhow!("PAM: open_session failed"))?;
        
        // Get user info
        self.get_user_info(username)
    }
    
    fn authenticate_shadow(&self, username: &str, password: &str) -> Result<UserInfo> {
        use std::fs::File;
        use std::io::{BufRead, BufReader};
        
        // Read /etc/passwd
        let passwd_file = File::open("/etc/passwd")?;
        let passwd_reader = BufReader::new(passwd_file);
        
        let mut user_info: Option<UserInfo> = None;
        
        for line in passwd_reader.lines() {
            let line = line?;
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 7 && parts[0] == username {
                user_info = Some(UserInfo {
                    username: parts[0].to_string(),
                    password: parts[1].to_string(),
                    uid: parts[2].parse()?,
                    gid: parts[3].parse()?,
                    gecos: parts[4].to_string(),
                    home: parts[5].to_string(),
                    shell: parts[6].to_string(),
                });
                break;
            }
        }
        
        let user_info = user_info.ok_or_else(|| anyhow::anyhow!("User not found"))?;
        
        // Check password from /etc/shadow
        let shadow_file = File::open("/etc/shadow")?;
        let shadow_reader = BufReader::new(shadow_file);
        
        let mut shadow_entry: Option<String> = None;
        
        for line in shadow_reader.lines() {
            let line = line?;
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 && parts[0] == username {
                shadow_entry = Some(parts[1].to_string());
                break;
            }
        }
        
        let shadow_entry = shadow_entry.ok_or_else(|| anyhow::anyhow!("No shadow entry"))?;
        
        // Verify password
        if !verify_password(password, &shadow_entry)? {
            return Err(anyhow::anyhow!("Authentication failed"));
        }
        
        Ok(user_info)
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
                return Ok(UserInfo {
                    username: parts[0].to_string(),
                    password: parts[1].to_string(),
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
    
    fn setup_environment(&self, user_info: &UserInfo, username: &str) -> Result<()> {
        env::set_var("USER", username);
        env::set_var("LOGNAME", username);
        env::set_var("HOME", &user_info.home);
        env::set_var("SHELL", &user_info.shell);
        env::set_var("PATH", "/usr/local/bin:/usr/bin:/bin");
        
        if !self.preserve_env {
            // Clear other environment variables
            let to_remove: Vec<String> = env::vars()
                .filter(|(k, _)| !["TERM", "DISPLAY", "XAUTHORITY"].contains(&k.as_str()))
                .map(|(k, _)| k)
                .collect();
            for k in to_remove {
                env::remove_var(k);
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
        
        // Change to home directory
        std::env::set_current_dir(&user_info.home)?;
        
        Ok(())
    }
    
    fn execute_shell(&self, user_info: &UserInfo) -> Result<()> {
        let shell = &user_info.shell;
        
        // Execute shell as login shell (prepend -)
        let shell_name = std::path::Path::new(shell)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("sh");
        
        let login_shell = format!("-{}", shell_name);
        
        let err = Command::new(shell)
            .arg(&login_shell)
            .exec();
        
        Err(anyhow::anyhow!("Failed to execute shell: {}", err))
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
    // Parse hash format: $id$salt$hash
    if hash.starts_with('$') {
        let parts: Vec<&str> = hash.split('$').collect();
        if parts.len() >= 4 {
            let id = parts[1];
            let salt = parts[2];
            let expected_hash = parts[3];
            
            let computed = match id {
                "1" => crypt_md5(password, salt)?,
                "5" => crypt_sha256(password, salt)?,
                "6" => crypt_sha512(password, salt)?,
                "y" => crypt_yescrypt(password, salt)?,
                _ => return Ok(false),
            };
            
            return Ok(computed == expected_hash);
        }
    }
    
    // DES crypt (legacy)
    #[cfg(feature = "libcrypt")]
    {
        use libcrypt::crypt;
        let computed = crypt(password, hash)?;
        return Ok(computed == hash);
    }
    
    Ok(false)
}

fn crypt_md5(password: &str, salt: &str) -> Result<String> {
    use md5::{Md5, Digest};
    let mut hasher = Md5::new();
    hasher.update(password.as_bytes());
    hasher.update(salt.as_bytes());
    // Simplified - real MD5 crypt is more complex
    Ok(format!("{:x}", hasher.finalize()))
}

fn crypt_sha256(password: &str, salt: &str) -> Result<String> {
    use sha2::{Sha256, Digest};
    let mut hasher = Sha256::new();
    hasher.update(password.as_bytes());
    hasher.update(salt.as_bytes());
    Ok(format!("{:x}", hasher.finalize()))
}

fn crypt_sha512(password: &str, salt: &str) -> Result<String> {
    use sha2::{Sha512, Digest};
    let mut hasher = Sha512::new();
    hasher.update(password.as_bytes());
    hasher.update(salt.as_bytes());
    Ok(format!("{:x}", hasher.finalize()))
}

fn crypt_yescrypt(password: &str, salt: &str) -> Result<String> {
    // Yescrypt implementation would go here
    // For now, fall back to SHA-512
    crypt_sha512(password, salt)
}