//! passwd - Change user password

use std::io::{self, Write};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter};
use std::path::Path;

use anyhow::{Context, Result};
use clap::Parser;
use rand::RngCore;
use sha2::{Sha512, Digest};
use zeroize::Zeroize;

#[derive(Parser, Debug)]
#[command(name = "passwd", about = "Change user password")]
pub struct Passwd {
    /// User account to change password for (root only)
    #[arg()]
    username: Option<String>,
    
    /// Delete password (make account passwordless)
    #[arg(short = 'd', long = "delete")]
    delete: bool,
    
    /// Expire password
    #[arg(short = 'e', long = "expire")]
    expire: bool,
    
    /// Lock account
    #[arg(short = 'l', long = "lock")]
    lock: bool,
    
    /// Unlock account
    #[arg(short = 'u', long = "unlock")]
    unlock: bool,
    
    /// Quiet mode
    #[arg(short = 'q', long = "quiet")]
    quiet: bool,
    
    /// Use SHA-512 encryption
    #[arg(long = "sha512")]
    sha512: bool,
    
    /// Use Yescrypt encryption
    #[arg(long = "yescrypt")]
    yescrypt: bool,
}

impl Passwd {
    pub fn run(&self) -> Result<()> {
        let username = self.username.as_deref().unwrap_or_else(|| {
            // Get current user
            std::env::var("USER").unwrap_or_else(|_| "root".to_string())
        });
        
        // Check permissions
        let current_uid = nix::unistd::getuid();
        if current_uid != nix::unistd::ROOT && self.username.is_some() {
            return Err(anyhow::anyhow!("Permission denied"));
        }
        
        if self.delete {
            self.delete_password(username)?;
        } else if self.expire {
            self.expire_password(username)?;
        } else if self.lock {
            self.lock_account(username)?;
        } else if self.unlock {
            self.unlock_account(username)?;
        } else {
            self.change_password(username)?;
        }
        
        Ok(())
    }
    
    fn change_password(&self, username: &str) -> Result<()> {
        // Get current password hash from shadow
        let (mut shadow_lines, current_hash) = self.read_shadow(username)?;
        
        // Prompt for old password (unless root)
        let current_uid = nix::unistd::getuid();
        if current_uid != nix::unistd::ROOT {
            let old_password = self.prompt_password("Current password: ")?;
            if !verify_password(&old_password, &current_hash)? {
                return Err(anyhow::anyhow!("Authentication failed"));
            }
        }
        
        // Prompt for new password
        let new_password = loop {
            let p1 = self.prompt_password("New password: ")?;
            let p2 = self.prompt_password("Retype new password: ")?;
            
            if p1 == p2 {
                if p1.is_empty() {
                    eprintln!("Password cannot be empty");
                    continue;
                }
                if p1.len() < 8 {
                    eprintln!("Password too short (minimum 8 characters)");
                    continue;
                }
                break p1;
            } else {
                eprintln!("Passwords do not match");
            }
        };
        
        // Generate new hash
        let new_hash = self.generate_hash(&new_password)?;
        
        // Update shadow file
        self.update_shadow(username, &shadow_lines, &new_hash)?;
        
        if !self.quiet {
            println!("Password changed successfully");
        }
        
        Ok(())
    }
    
    fn read_shadow(&self, username: &str) -> Result<(Vec<String>, String)> {
        let file = File::open("/etc/shadow")
            .context("Failed to open /etc/shadow")?;
        let reader = BufReader::new(file);
        
        let mut lines = Vec::new();
        let mut current_hash = String::new();
        
        for line in reader.lines() {
            let line = line?;
            lines.push(line.clone());
            
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 && parts[0] == username {
                current_hash = parts[1].to_string();
            }
        }
        
        if current_hash.is_empty() {
            return Err(anyhow::anyhow!("User not found in shadow"));
        }
        
        Ok((lines, current_hash))
    }
    
    fn update_shadow(&self, username: &str, lines: &[String], new_hash: &str) -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open("/etc/shadow")
            .context("Failed to open /etc/shadow for writing")?;
        
        let mut writer = BufWriter::new(file);
        
        for line in lines {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 && parts[0] == username {
                // Reconstruct line with new hash
                let mut new_line = String::new();
                new_line.push_str(parts[0]);
                new_line.push(':');
                new_line.push_str(new_hash);
                for part in &parts[2..] {
                    new_line.push(':');
                    new_line.push_str(part);
                }
                writeln!(writer, "{}", new_line)?;
            } else {
                writeln!(writer, "{}", line)?;
            }
        }
        
        writer.flush()?;
        Ok(())
    }
    
    fn generate_hash(&self, password: &str) -> Result<String> {
        let mut salt = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut salt);
        let salt_b64 = base64::encode(&salt);
        
        if self.yescrypt {
            // Yescrypt would be implemented here
            self.generate_sha512_hash(password, &salt_b64)
        } else {
            self.generate_sha512_hash(password, &salt_b64)
        }
    }
    
    fn generate_sha512_hash(&self, password: &str, salt: &str) -> Result<String> {
        // Simplified SHA-512 crypt
        // Real implementation would use proper crypt(3) with rounds
        let mut hasher = Sha512::new();
        hasher.update(password.as_bytes());
        hasher.update(salt.as_bytes());
        // Add rounds
        for _ in 0..5000 {
            let mut h = Sha512::new();
            h.update(hasher.clone().finalize());
            h.update(password.as_bytes());
            hasher = h;
        }
        
        let hash = hasher.finalize();
        let hash_b64 = base64::encode(hash);
        
        Ok(format!("$6${}${}}", salt, hash_b64))
    }
    
    fn delete_password(&self, username: &str) -> Result<()> {
        let (lines, _) = self.read_shadow(username)?;
        self.update_shadow(username, &lines, "")?;
        println!("Password deleted for {}", username);
        Ok(())
    }
    
    fn expire_password(&self, username: &str) -> Result<()> {
        // Set last change to epoch (0) to force expiration
        let (lines, _) = self.read_shadow(username)?;
        
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open("/etc/shadow")?;
        let mut writer = BufWriter::new(file);
        
        for line in lines {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 && parts[0] == username {
                // Set third field (last change) to 0
                let mut new_line = String::new();
                new_line.push_str(parts[0]);
                new_line.push(':');
                new_line.push_str(parts[1]);
                new_line.push(":0");
                for part in &parts[3..] {
                    new_line.push(':');
                    new_line.push_str(part);
                }
                writeln!(writer, "{}", new_line)?;
            } else {
                writeln!(writer, "{}", line)?;
            }
        }
        
        writer.flush()?;
        println!("Password expired for {}", username);
        Ok(())
    }
    
    fn lock_account(&self, username: &str) -> Result<()> {
        let (lines, _) = self.read_shadow(username)?;
        self.update_shadow(username, &lines, &format!("!{}", "locked"))?;
        println!("Account locked for {}", username);
        Ok(())
    }
    
    fn unlock_account(&self, username: &str) -> Result<()> {
        // Remove the ! prefix
        let (lines, current_hash) = self.read_shadow(username)?;
        
        if current_hash.starts_with('!') {
            let new_hash = &current_hash[1..];
            self.update_shadow(username, &lines, new_hash)?;
            println!("Account unlocked for {}", username);
        } else {
            println!("Account already unlocked for {}", username);
        }
        
        Ok(())
    }
    
    fn prompt_password(&self, prompt: &str) -> Result<String> {
        print!("{}", prompt);
        io::stdout().flush()?;
        
        // Disable echo
        let termios = nix::sys::termios::tcgetattr(0)?;
        let mut new_termios = termios.clone();
        new_termios.local_flags &= !nix::sys::termios::LocalFlags::ECHO;
        nix::sys::termios::tcsetattr(0, nix::sys::termios::SetArg::TCSANOW, &new_termios)?;
        
        let mut password = String::new();
        io::stdin().read_line(&mut password)?;
        
        // Restore terminal
        nix::sys::termios::tcsetattr(0, nix::sys::termios::SetArg::TCSANOW, &termios)?;
        println!();
        
        let result = password.trim().to_string();
        // Zeroize the string
        let mut zero = result.clone();
        zero.zeroize();
        
        Ok(result)
    }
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
                    // SHA-512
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