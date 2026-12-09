use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
#[cfg(target_family = "unix")]
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;
#[cfg(target_family = "unix")]
use users::{get_user_by_name, get_user_by_uid, User};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfo {
    pub username: String,
    pub uid: u32,
    pub gid: u32,
    pub fullname: String,
    pub home: String,
    pub shell: String,
    pub groups: Vec<String>,
    pub locked: bool,
    pub expired: bool,
    pub expire_date: Option<String>,
    pub last_change: Option<String>,
}

pub struct UserManager;

impl UserManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_users(&self) -> Result<Vec<UserInfo>> {
        let mut users = Vec::new();
        
        let content = fs::read_to_string("/etc/passwd")?;
        for line in content.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 7 {
                let username = parts[0].to_string();
                let uid = parts[2].parse().unwrap_or(0);
                let gid = parts[3].parse().unwrap_or(0);
                let fullname = parts[4].to_string();
                let home = parts[5].to_string();
                let shell = parts[6].to_string();

                // Get groups
                let groups = self.get_user_groups(&username).unwrap_or_default();

                // Check if locked
                let locked = self.is_locked(&username).unwrap_or(false);
                let expired = self.is_expired(&username).unwrap_or(false);
                let expire_date = self.get_expire_date(&username);
                let last_change = self.get_last_change(&username);

                users.push(UserInfo {
                    username,
                    uid,
                    gid,
                    fullname,
                    home,
                    shell,
                    groups,
                    locked,
                    expired,
                    expire_date,
                    last_change,
                });
            }
        }

        users.sort_by(|a, b| a.uid.cmp(&b.uid));
        Ok(users)
    }

    #[cfg(target_family = "unix")]
    pub fn get_user(&self, username: &str) -> Result<UserInfo> {
        let user = get_user_by_name(username)
            .context(format!("User '{}' not found", username))?;

        let groups = self.get_user_groups(username).unwrap_or_default();
        let locked = self.is_locked(username).unwrap_or(false);
        let expired = self.is_expired(username).unwrap_or(false);
        let expire_date = self.get_expire_date(username);
        let last_change = self.get_last_change(username);

        Ok(UserInfo {
            username: user.name().to_string_lossy().to_string(),
            uid: user.uid(),
            gid: user.primary_group_id(),
            fullname: String::new(), // Would need to parse /etc/passwd for this
            home: user.home_dir().to_string_lossy().to_string(),
            shell: user.shell().to_string_lossy().to_string(),
            groups,
            locked,
            expired,
            expire_date,
            last_change,
        })
    }

    #[cfg(not(target_family = "unix"))]
    pub fn get_user(&self, _username: &str) -> Result<UserInfo> {
        anyhow::bail!("User lookup not supported on this platform")
    }

    fn get_user_groups(&self, username: &str) -> Result<Vec<String>> {
        let output = Command::new("groups")
            .arg(username)
            .output()
            .context("Failed to run groups")?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let parts: Vec<&str> = stdout.split(':').collect();
        if parts.len() >= 2 {
            Ok(parts[1].split_whitespace().map(|s| s.to_string()).collect())
        } else {
            Ok(Vec::new())
        }
    }

    fn is_locked(&self, username: &str) -> Result<bool> {
        let output = Command::new("passwd")
            .args(["-S", username])
            .output()
            .context("Failed to check lock status")?;

        if !output.status.success() {
            return Ok(false);
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let parts: Vec<&str> = stdout.split_whitespace().collect();
        if parts.len() >= 2 {
            Ok(parts[1] == "L" || parts[1] == "LK")
        } else {
            Ok(false)
        }
    }

    fn is_expired(&self, username: &str) -> Result<bool> {
        let output = Command::new("chage")
            .args(["-l", username])
            .output()
            .context("Failed to check expiry")?;

        if !output.status.success() {
            return Ok(false);
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            if line.contains("Account expires") {
                let parts: Vec<&str> = line.split(':').collect();
                if parts.len() >= 2 {
                    let date_str = parts[1].trim();
                    if date_str != "never" {
                        // Check if expired
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    fn get_expire_date(&self, username: &str) -> Option<String> {
        let output = Command::new("chage")
            .args(["-l", username])
            .output()
            .ok()?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            if line.contains("Account expires") {
                let parts: Vec<&str> = line.split(':').collect();
                if parts.len() >= 2 {
                    let date_str = parts[1].trim();
                    if date_str != "never" {
                        return Some(date_str.to_string());
                    }
                }
            }
        }
        None
    }

    fn get_last_change(&self, username: &str) -> Option<String> {
        let output = Command::new("chage")
            .args(["-l", username])
            .output()
            .ok()?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            if line.contains("Last password change") {
                let parts: Vec<&str> = line.split(':').collect();
                if parts.len() >= 2 {
                    return Some(parts[1].trim().to_string());
                }
            }
        }
        None
    }

    pub fn add_user(
        &self,
        username: &str,
        fullname: Option<&str>,
        home: Option<&Path>,
        shell: Option<&str>,
        uid: Option<u32>,
        gid: Option<u32>,
        groups: &[String],
        create_home: bool,
        system: bool,
        no_user_group: bool,
    ) -> Result<()> {
        let mut args = vec!["useradd"];
        
        if system {
            args.push("-r");
        }
        
        if no_user_group {
            args.push("-N");
        }
        
        if let Some(uid) = uid {
            args.extend(["-u", &uid.to_string()]);
        }
        
        if let Some(gid) = gid {
            args.extend(["-g", &gid.to_string()]);
        }
        
        if let Some(fullname) = fullname {
            args.extend(["-c", fullname]);
        }
        
        if let Some(home) = home {
            args.extend(["-d", home.to_str().unwrap()]);
        }
        
        if let Some(shell) = shell {
            args.extend(["-s", shell]);
        }
        
        if create_home {
            args.push("-m");
        }
        
        if !groups.is_empty() {
            args.extend(["-G", &groups.join(",")]);
        }
        
        args.push(username);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run useradd")?;

        if !output.status.success() {
            anyhow::bail!("useradd failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn delete_user(&self, username: &str, remove_home: bool, remove_mail: bool) -> Result<()> {
        let mut args = vec!["userdel"];
        
        if remove_home {
            args.push("-r");
        }
        
        if remove_mail {
            args.push("-Z");
        }
        
        args.push(username);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run userdel")?;

        if !output.status.success() {
            anyhow::bail!("userdel failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn modify_user(
        &self,
        username: &str,
        new_name: Option<&str>,
        fullname: Option<&str>,
        home: Option<&Path>,
        shell: Option<&str>,
        uid: Option<u32>,
        gid: Option<u32>,
        groups: &[String],
        append_groups: bool,
        lock: bool,
        unlock: bool,
        expire: Option<&str>,
    ) -> Result<()> {
        let mut args = vec!["usermod"];
        
        if let Some(new_name) = new_name {
            args.extend(["-l", new_name]);
        }
        
        if let Some(fullname) = fullname {
            args.extend(["-c", fullname]);
        }
        
        if let Some(home) = home {
            args.extend(["-d", home.to_str().unwrap()]);
        }
        
        if let Some(shell) = shell {
            args.extend(["-s", shell]);
        }
        
        if let Some(uid) = uid {
            args.extend(["-u", &uid.to_string()]);
        }
        
        if let Some(gid) = gid {
            args.extend(["-g", &gid.to_string()]);
        }
        
        if !groups.is_empty() {
            if append_groups {
                args.extend(["-a", "-G", &groups.join(",")]);
            } else {
                args.extend(["-G", &groups.join(",")]);
            }
        }
        
        if lock {
            args.push("-L");
        }
        
        if unlock {
            args.push("-U");
        }
        
        if let Some(expire) = expire {
            args.extend(["-e", expire]);
        }
        
        args.push(username);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run usermod")?;

        if !output.status.success() {
            anyhow::bail!("usermod failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn change_password(
        &self,
        username: &str,
        password: Option<&str>,
        lock: bool,
        unlock: bool,
        expire: bool,
    ) -> Result<()> {
        let mut args = vec!["passwd"];
        
        if lock {
            args.push("-l");
        }
        
        if unlock {
            args.push("-u");
        }
        
        if expire {
            args.push("-e");
        }
        
        args.push(username);

        let mut cmd = Command::new(args[0])
            .args(&args[1..])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run passwd")?;

        if let Some(pwd) = password {
            if let Some(mut stdin) = cmd.stdin.take() {
                use std::io::Write;
                stdin.write_all(format!("{}\n{}\n", pwd, pwd).as_bytes())?;
            }
        }

        let output = cmd.wait_with_output()?;
        if !output.status.success() {
            anyhow::bail!("passwd failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }
}

impl fmt::Display for UserInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = if self.locked { "L" } else if self.expired { "E" } else { " " };
        write!(f, "{} {:<20} {:<6} {:<6} {:<20} {}", 
            status, self.username, self.uid, self.gid, self.home, self.shell)
    }
}

impl UserInfo {
    pub fn detailed(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("User: {}\n", self.username));
        out.push_str(&format!("  UID:          {}\n", self.uid));
        out.push_str(&format!("  GID:          {}\n", self.gid));
        out.push_str(&format!("  Full Name:    {}\n", self.fullname));
        out.push_str(&format!("  Home:         {}\n", self.home));
        out.push_str(&format!("  Shell:        {}\n", self.shell));
        out.push_str(&format!("  Groups:       {}\n", self.groups.join(", ")));
        out.push_str(&format!("  Locked:       {}\n", if self.locked { "Yes" } else { "No" }));
        out.push_str(&format!("  Expired:      {}\n", if self.expired { "Yes" } else { "No" }));
        if let Some(date) = &self.expire_date {
            out.push_str(&format!("  Expire Date:  {}\n", date));
        }
        if let Some(date) = &self.last_change {
            out.push_str(&format!("  Last Change:  {}\n", date));
        }
        out
    }
}

use std::fmt;