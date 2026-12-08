//! ss - Socket statistics

use anyhow::{Context, Result};
use clap::Parser;
use rtnetlink::{new_connection, Handle};

#[derive(Parser, Debug)]
#[command(name = "ss", about = "Socket statistics")]
pub struct Ss {
    /// Show listening sockets
    #[arg(short = 'l', long = "listen")]
    listen: bool,
    
    /// Show all sockets
    #[arg(short = 'a', long = "all")]
    all: bool,
    
    /// Show TCP sockets
    #[arg(short = 't', long = "tcp")]
    tcp: bool,
    
    /// Show UDP sockets
    #[arg(short = 'u', long = "udp")]
    udp: bool,
    
    /// Show UNIX sockets
    #[arg(short = 'x', long = "unix")]
    unix: bool,
    
    /// Show raw sockets
    #[arg(short = 'w', long = "raw")]
    raw: bool,
    
    /// Show process information
    #[arg(short = 'p', long = "processes")]
    processes: bool,
    
    /// Show extended information
    #[arg(short = 'e', long = "extended")]
    extended: bool,
    
    /// Show memory information
    #[arg(short = 'm', long = "memory")]
    memory: bool,
    
    /// Show socket options
    #[arg(short = 'o', long = "options")]
    options: bool,
    
    /// Show timer information
    #[arg(short = 'i', long = "info")]
    info: bool,
    
    /// Show SELinux context
    #[arg(short = 'Z', long = "context")]
    context: bool,
    
    /// Filter by state
    #[arg(long = "state")]
    state: Option<String>,
    
    /// Filter by address
    #[arg(short = '4', long = "ipv4")]
    ipv4: bool,
    
    #[arg(short = '6', long = "ipv6")]
    ipv6: bool,
    
    /// Numeric output (don't resolve names)
    #[arg(short = 'n', long = "numeric")]
    numeric: bool,
    
    /// Resolve addresses
    #[arg(short = 'r', long = "resolve")]
    resolve: bool,
}

impl Ss {
    pub fn run(&self) -> Result<()> {
        let (connection, handle, _) = new_connection()?;
        tokio::spawn(connection);
        
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async {
            self.show_sockets(&handle).await
        })?;
        
        Ok(())
    }
    
    async fn show_sockets(&self, handle: &Handle) -> Result<()> {
        // Get TCP sockets
        if self.tcp || (!self.udp && !self.unix && !self.raw) {
            self.show_tcp_sockets(handle).await?;
        }
        
        // Get UDP sockets
        if self.udp || (!self.tcp && !self.unix && !self.raw) {
            self.show_udp_sockets(handle).await?;
        }
        
        // Get UNIX sockets
        if self.unix {
            self.show_unix_sockets(handle).await?;
        }
        
        Ok(())
    }
    
    async fn show_tcp_sockets(&self, handle: &Handle) -> Result<()> {
        let mut sockets = handle.socket().get().execute();
        
        println!("State      Recv-Q Send-Q Local Address:Port               Peer Address:Port");
        
        while let Some(socket) = sockets.next().await {
            let socket = socket?;
            
            // Filter by protocol (TCP = IPPROTO_TCP = 6)
            if socket.header.protocol != 6 {
                continue;
            }
            
            // Filter by state
            if let Some(state_filter) = &self.state {
                let state_str = format!("{:?}", socket.state.unwrap_or_default());
                if !state_str.eq_ignore_ascii_case(state_filter) {
                    continue;
                }
            }
            
            // Filter listening vs all
            if !self.all && !self.listen {
                if socket.state != Some(rtnetlink::packet::nlas::socket::State::Listen) {
                    continue;
                }
            }
            
            if self.listen && socket.state != Some(rtnetlink::packet::nlas::socket::State::Listen) {
                continue;
            }
            
            self.print_socket(&socket).await?;
        }
        
        Ok(())
    }
    
    async fn show_udp_sockets(&self, handle: &Handle) -> Result<()> {
        let mut sockets = handle.socket().get().execute();
        
        while let Some(socket) = sockets.next().await {
            let socket = socket?;
            
            // Filter by protocol (UDP = IPPROTO_UDP = 17)
            if socket.header.protocol != 17 {
                continue;
            }
            
            self.print_socket(&socket).await?;
        }
        
        Ok(())
    }
    
    async fn show_unix_sockets(&self, handle: &Handle) -> Result<()> {
        let mut sockets = handle.socket().get().execute();
        
        println!("State      Recv-Q Send-Q Local Address:Port               Peer Address:Port");
        
        while let Some(socket) = sockets.next().await {
            let socket = socket?;
            
            // Filter by protocol (UNIX = 0)
            if socket.header.protocol != 0 {
                continue;
            }
            
            self.print_socket(&socket).await?;
        }
        
        Ok(())
    }
    
    async fn print_socket(&self, socket: &rtnetlink::packet::nlas::socket::SocketInfo) -> Result<()> {
        let state = match socket.state {
            Some(s) => format!("{:?}", s),
            None => "UNKNOWN".to_string(),
        };
        
        let mut output = format!("{:<10}", state);
        
        // Receive queue
        output.push_str(&format!(" {:>6} ", socket.rcv_queue.unwrap_or(0)));
        
        // Send queue
        output.push_str(&format!(" {:>6} ", socket.snd_queue.unwrap_or(0)));
        
        // Local address
        if let Some(local_addr) = &socket.local_address {
            output.push_str(&format!("{}", local_addr));
        } else {
            output.push_str("*");
        }
        
        if let Some(local_port) = socket.local_port {
            output.push_str(&format!(":{}", local_port));
        } else {
            output.push_str(":*");
        }
        
        output.push_str("               ");
        
        // Peer address
        if let Some(peer_addr) = &socket.peer_address {
            output.push_str(&format!("{}", peer_addr));
        } else {
            output.push_str("*");
        }
        
        if let Some(peer_port) = socket.peer_port {
            output.push_str(&format!(":{}", peer_port));
        } else {
            output.push_str(":*");
        }
        
        // Process info
        if self.processes {
            if let Some(pid) = socket.pid {
                output.push_str(&format!(" pid={}", pid));
            }
            if let Some(comm) = &socket.comm {
                output.push_str(&format!(" comm={}", comm));
            }
        }
        
        // Extended info
        if self.extended {
            if let Some(uid) = socket.uid {
                output.push_str(&format!(" uid={}", uid));
            }
            if let Some(inode) = socket.inode {
                output.push_str(&format!(" ino={}", inode));
            }
        }
        
        // Memory info
        if self.memory {
            if let Some(rmem) = socket.rcv_buf {
                output.push_str(&format!(" rmem={}", rmem));
            }
            if let Some(wmem) = socket.snd_buf {
                output.push_str(&format!(" wmem={}", wmem));
            }
        }
        
        // Timer info
        if self.info {
            if let Some(retrans) = socket.retransmits {
                output.push_str(&format!(" retrans={}", retrans));
            }
            if let Some(rto) = socket.rto {
                output.push_str(&format!(" rto={}", rto));
            }
            if let Some(ato) = socket.ato {
                output.push_str(&format!(" ato={}", ato));
            }
        }
        
        println!("{}", output);
        
        Ok(())
    }
}