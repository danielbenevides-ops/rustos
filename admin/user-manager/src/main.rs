use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, warn};

mod user;
mod group;
mod sudo;
mod shadow;
mod tui;

use user::UserManager;
use group::GroupManager;
use sudo::SudoManager;

#[derive(Parser)]
#[command(name = "usrmgr", version, about = "User and group management")]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,

    /// Use TUI mode
    #[arg(long)]
    tui: bool,
}

#[derive(Subcommand)]
enum Command {
    /// User management
    User {
        #[command(subcommand)]
        command: UserCommand,
    },
    /// Group management
    Group {
        #[command(subcommand)]
        command: GroupCommand,
    },
    /// Sudo management
    Sudo {
        #[command(subcommand)]
        command: SudoCommand,
    },
    /// Show system users
    ListUsers,
    /// Show system groups
    ListGroups,
    /// Run interactive TUI
    Interactive,
}

#[derive(Subcommand)]
enum UserCommand {
    /// Add a new user
    Add {
        username: String,
        /// Full name
        #[arg(short, long)]
        fullname: Option<String>,
        /// Home directory
        #[arg(short, long)]
        home: Option<PathBuf>,
        /// Shell
        #[arg(short, long)]
        shell: Option<String>,
        /// User ID
        #[arg(short, long)]
        uid: Option<u32>,
        /// Primary group
        #[arg(short, long)]
        gid: Option<u32>,
        /// Additional groups
        #[arg(short, long)]
        groups: Vec<String>,
        /// Create home directory
        #[arg(long, default_value = "true")]
        create_home: bool,
        /// System user
        #[arg(long)]
        system: bool,
        /// No user group
        #[arg(long)]
        no_user_group: bool,
    },
    /// Delete a user
    Del {
        username: String,
        /// Remove home directory
        #[arg(long)]
        remove_home: bool,
        /// Remove mail spool
        #[arg(long)]
        remove_mail: bool,
    },
    /// Modify a user
    Mod {
        username: String,
        /// New username
        #[arg(long)]
        new_name: Option<String>,
        /// New full name
        #[arg(long)]
        fullname: Option<String>,
        /// New home directory
        #[arg(long)]
        home: Option<PathBuf>,
        /// New shell
        #[arg(long)]
        shell: Option<String>,
        /// New UID
        #[arg(long)]
        uid: Option<u32>,
        /// New primary GID
        #[arg(long)]
        gid: Option<u32>,
        /// Additional groups
        #[arg(long)]
        groups: Vec<String>,
        /// Append to groups
        #[arg(long)]
        append_groups: bool,
        /// Lock account
        #[arg(long)]
        lock: bool,
        /// Unlock account
        #[arg(long)]
        unlock: bool,
        /// Expire date (YYYY-MM-DD)
        #[arg(long)]
        expire: Option<String>,
    },
    /// Change password
    Passwd {
        username: String,
        /// New password (if not provided, prompt)
        #[arg(short, long)]
        password: Option<String>,
        /// Lock password
        #[arg(long)]
        lock: bool,
        /// Unlock password
        #[arg(long)]
        unlock: bool,
        /// Expire password
        #[arg(long)]
        expire: bool,
    },
    /// Show user info
    Show { username: String },
    /// List all users
    List,
}

#[derive(Subcommand)]
enum GroupCommand {
    /// Add a new group
    Add {
        groupname: String,
        /// Group ID
        #[arg(short, long)]
        gid: Option<u32>,
        /// System group
        #[arg(long)]
        system: bool,
    },
    /// Delete a group
    Del { groupname: String },
    /// Modify a group
    Mod {
        groupname: String,
        /// New group name
        #[arg(long)]
        new_name: Option<String>,
        /// New GID
        #[arg(long)]
        gid: Option<u32>,
    },
    /// Show group info
    Show { groupname: String },
    /// List all groups
    List,
    /// Add user to group
    AddUser { groupname: String, username: String },
    /// Remove user from group
    DelUser { groupname: String, username: String },
}

#[derive(Subcommand)]
enum SudoCommand {
    /// List sudoers
    List,
    /// Add sudo rule
    Add {
        user: String,
        /// Run as user
        #[arg(long, default_value = "root")]
        runas: String,
        /// Host
        #[arg(long, default_value = "ALL")]
        host: String,
        /// Commands
        #[arg(long, default_value = "ALL")]
        commands: String,
        /// No password
        #[arg(long)]
        nopasswd: bool,
    },
    /// Remove sudo rule
    Remove { user: String },
    /// Edit sudoers file
    Edit,
    /// Check sudo access
    Check { user: String, command: String },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let user_mgr = UserManager::new();
    let group_mgr = GroupManager::new();
    let sudo_mgr = SudoManager::new();

    match cli.command {
        Command::User { command } => {
            match command {
                UserCommand::Add { username, fullname, home, shell, uid, gid, groups, create_home, system, no_user_group } => {
                    user_mgr.add_user(&username, fullname.as_deref(), home.as_deref(), shell.as_deref(), uid, gid, &groups, create_home, system, no_user_group)?;
                    info!("User '{}' added", username);
                }
                UserCommand::Del { username, remove_home, remove_mail } => {
                    user_mgr.delete_user(&username, remove_home, remove_mail)?;
                    info!("User '{}' deleted", username);
                }
                UserCommand::Mod { username, new_name, fullname, home, shell, uid, gid, groups, append_groups, lock, unlock, expire } => {
                    user_mgr.modify_user(&username, new_name.as_deref(), fullname.as_deref(), home.as_deref(), shell.as_deref(), uid, gid, &groups, append_groups, lock, unlock, expire.as_deref())?;
                    info!("User '{}' modified", username);
                }
                UserCommand::Passwd { username, password, lock, unlock, expire } => {
                    user_mgr.change_password(&username, password.as_deref(), lock, unlock, expire)?;
                    info!("Password changed for '{}'", username);
                }
                UserCommand::Show { username } => {
                    let user = user_mgr.get_user(&username)?;
                    println!("{}", user.detailed());
                }
                UserCommand::List => {
                    let users = user_mgr.list_users()?;
                    for user in users {
                        println!("{}", user);
                    }
                }
            }
        }
        Command::Group { command } => {
            match command {
                GroupCommand::Add { groupname, gid, system } => {
                    group_mgr.add_group(&groupname, gid, system)?;
                    info!("Group '{}' added", groupname);
                }
                GroupCommand::Del { groupname } => {
                    group_mgr.delete_group(&groupname)?;
                    info!("Group '{}' deleted", groupname);
                }
                GroupCommand::Mod { groupname, new_name, gid } => {
                    group_mgr.modify_group(&groupname, new_name.as_deref(), gid)?;
                    info!("Group '{}' modified", groupname);
                }
                GroupCommand::Show { groupname } => {
                    let group = group_mgr.get_group(&groupname)?;
                    println!("{}", group.detailed());
                }
                GroupCommand::List => {
                    let groups = group_mgr.list_groups()?;
                    for group in groups {
                        println!("{}", group);
                    }
                }
                GroupCommand::AddUser { groupname, username } => {
                    group_mgr.add_user_to_group(&groupname, &username)?;
                    info!("User '{}' added to group '{}'", username, groupname);
                }
                GroupCommand::DelUser { groupname, username } => {
                    group_mgr.remove_user_from_group(&groupname, &username)?;
                    info!("User '{}' removed from group '{}'", username, groupname);
                }
            }
        }
        Command::Sudo { command } => {
            match command {
                SudoCommand::List => {
                    let rules = sudo_mgr.list_rules()?;
                    for rule in rules {
                        println!("{}", rule);
                    }
                }
                SudoCommand::Add { user, runas, host, commands, nopasswd } => {
                    sudo_mgr.add_rule(&user, &runas, &host, &commands, nopasswd)?;
                    info!("Sudo rule added for '{}'", user);
                }
                SudoCommand::Remove { user } => {
                    sudo_mgr.remove_rule(&user)?;
                    info!("Sudo rule removed for '{}'", user);
                }
                SudoCommand::Edit => {
                    sudo_mgr.edit_sudoers()?;
                }
                SudoCommand::Check { user, command } => {
                    let allowed = sudo_mgr.check_access(&user, &command)?;
                    if allowed {
                        println!("Allowed");
                    } else {
                        println!("Denied");
                    }
                }
            }
        }
        Command::ListUsers => {
            let users = user_mgr.list_users()?;
            for user in users {
                println!("{}", user);
            }
        }
        Command::ListGroups => {
            let groups = group_mgr.list_groups()?;
            for group in groups {
                println!("{}", group);
            }
        }
        Command::Interactive => {
            tui::run_tui(user_mgr, group_mgr, sudo_mgr).await?;
        }
    }

    Ok(())
}