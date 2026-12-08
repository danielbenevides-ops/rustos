//! rustos-login-tools: Login utilities for rustos

use std::io::{self, Write};
use std::process;

use clap::Parser;

mod login;
mod passwd;
mod su;
mod sudo;

use login::Login;
use passwd::Passwd;
use su::Su;
use sudo::Sudo;

#[derive(Parser, Debug)]
#[command(name = "rustos-login", version, about = "Login utilities")]
enum Command {
    /// Login program
    Login(Login),
    /// Change user password
    Passwd(Passwd),
    /// Switch user
    Su(Su),
    /// Execute command as another user
    Sudo(Sudo),
}

fn main() {
    let cmd = Command::parse();
    
    let result = match cmd {
        Command::Login(cmd) => cmd.run(),
        Command::Passwd(cmd) => cmd.run(),
        Command::Su(cmd) => cmd.run(),
        Command::Sudo(cmd) => cmd.run(),
    };
    
    if let Err(e) = result {
        eprintln!("Error: {}", e);
        process::exit(1);
    }
}