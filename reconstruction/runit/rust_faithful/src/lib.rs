#[cfg(target_family = "unix")]
pub mod supervise;
#[cfg(target_family = "unix")]
pub mod service;
#[cfg(target_family = "unix")]
pub mod protocol;
#[cfg(target_family = "unix")]
pub mod util;

#[cfg(target_family = "unix")]
mod unix {
    pub use crate::supervise::*;
    pub use crate::service::*;
    pub use crate::protocol::*;
    pub use crate::util::*;
}

#[cfg(not(target_family = "unix"))]
mod stubs {
    use std::error::Error;
    use std::fmt;
    
    #[derive(Debug)]
    pub struct RunitError(pub String);
    
    impl fmt::Display for RunitError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{}", self.0)
        }
    }
    
    impl Error for RunitError {}
    
    pub type Result<T> = std::result::Result<T, RunitError>;
    
    pub const RUNIT_VERSION: &str = "2.1.2";
    pub const SUPERVISE_DIR: &str = "supervise";
    pub const CONTROL_PIPE: &str = "control";
    pub const STATUS_FILE: &str = "status";
    pub const OK_PIPE: &str = "ok";
    
    pub const SERVICE_RUN: &str = "run";
    pub const SERVICE_FINISH: &str = "finish";
    pub const SERVICE_LOG_RUN: &str = "log/run";
    
    pub const DEFAULT_SCAN_INTERVAL: u64 = 5;
    
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ServiceState {
        Down,
        Run,
        Finish,
    }
    
    impl ServiceState {
        pub fn as_str(&self) -> &'static str {
            match self {
                ServiceState::Down => "down",
                ServiceState::Run => "run",
                ServiceState::Finish => "finish",
            }
        }
    }
    
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ControlCommand {
        Up,
        Down,
        Once,
        Pause,
        Cont,
        Term,
        Kill,
        Exit,
        User1,
        User2,
        Custom(u8),
    }
    
    impl ControlCommand {
        pub fn from_byte(b: u8) -> Option<Self> {
            match b {
                b'u' => Some(ControlCommand::Up),
                b'd' => Some(ControlCommand::Down),
                b'o' => Some(ControlCommand::Once),
                b'p' => Some(ControlCommand::Pause),
                b'c' => Some(ControlCommand::Cont),
                b't' => Some(ControlCommand::Term),
                b'k' => Some(ControlCommand::Kill),
                b'x' => Some(ControlCommand::Exit),
                b'1' => Some(ControlCommand::User1),
                b'2' => Some(ControlCommand::User2),
                b'a'..=b'z' => Some(ControlCommand::Custom(b)),
                b'A'..=b'Z' => Some(ControlCommand::Custom(b)),
                _ => None,
            }
        }
        
        pub fn as_byte(&self) -> u8 {
            match self {
                ControlCommand::Up => b'u',
                ControlCommand::Down => b'd',
                ControlCommand::Once => b'o',
                ControlCommand::Pause => b'p',
                ControlCommand::Cont => b'c',
                ControlCommand::Term => b't',
                ControlCommand::Kill => b'k',
                ControlCommand::Exit => b'x',
                ControlCommand::User1 => b'1',
                ControlCommand::User2 => b'2',
                ControlCommand::Custom(b) => *b,
            }
        }
    }
    
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SvCommand {
        Start,
        Stop,
        Restart,
        Status,
        Up,
        Down,
        Once,
        Pause,
        Cont,
        Term,
        Kill,
        Exit,
        User1,
        User2,
        Check,
        CheckRaw,
    }
    
    impl SvCommand {
        pub fn from_str(s: &str) -> Option<Self> {
            match s {
                "start" => Some(SvCommand::Start),
                "stop" => Some(SvCommand::Stop),
                "restart" => Some(SvCommand::Restart),
                "status" => Some(SvCommand::Status),
                "up" => Some(SvCommand::Up),
                "down" => Some(SvCommand::Down),
                "once" => Some(SvCommand::Once),
                "pause" => Some(SvCommand::Pause),
                "cont" => Some(SvCommand::Cont),
                "term" => Some(SvCommand::Term),
                "kill" => Some(SvCommand::Kill),
                "exit" => Some(SvCommand::Exit),
                "1" => Some(SvCommand::User1),
                "2" => Some(SvCommand::User2),
                "check" => Some(SvCommand::Check),
                "checkraw" => Some(SvCommand::CheckRaw),
                _ => None,
            }
        }
        
        pub fn to_control_command(&self) -> Option<ControlCommand> {
            match self {
                SvCommand::Up => Some(ControlCommand::Up),
                SvCommand::Down => Some(ControlCommand::Down),
                SvCommand::Once => Some(ControlCommand::Once),
                SvCommand::Pause => Some(ControlCommand::Pause),
                SvCommand::Cont => Some(ControlCommand::Cont),
                SvCommand::Term => Some(ControlCommand::Term),
                SvCommand::Kill => Some(ControlCommand::Kill),
                SvCommand::Exit => Some(ControlCommand::Exit),
                SvCommand::User1 => Some(ControlCommand::User1),
                SvCommand::User2 => Some(ControlCommand::User2),
                _ => None,
            }
        }
    }
    
    pub fn parse_env_dir(_env_dir: &std::path::Path) -> Result<Vec<(String, String)>> {
        Ok(Vec::new())
    }
    
    pub fn setup_signals() -> Result<()> {
        Err(RunitError("Not supported on this platform".into()))
    }
}

#[cfg(not(target_family = "unix"))]
pub use stubs::*;

#[cfg(target_family = "unix")]
pub use unix::*;