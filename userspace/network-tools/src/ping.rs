//! ping - Send ICMP ECHO_REQUEST packets

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::os::unix::io::AsRawFd;
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};
use clap::Parser;
use nix::sys::socket::{self, AddressFamily, MsgFlags, SockFlag, SockType, sockopt};
use nix::sys::time::TimeVal;
use pnet::packet::icmp::{IcmpPacket, IcmpTypes, echo_request::EchoRequestPacket, IcmpCode};
use pnet::packet::icmpv6::{Icmpv6Packet, Icmpv6Types, echo_request::EchoRequestPacket as Icmpv6EchoRequestPacket};
use pnet::packet::ipv4::Ipv4Packet;
use pnet::packet::ipv6::Ipv6Packet;
use pnet::packet::Packet;
use pnet::util;

#[derive(Parser, Debug)]
#[command(name = "ping", about = "Send ICMP ECHO_REQUEST packets")]
pub struct Ping {
    /// Target host
    #[arg()]
    host: String,
    
    /// Number of packets to send
    #[arg(short = 'c', long = "count")]
    count: Option<u32>,
    
    /// Interval between packets (seconds)
    #[arg(short = 'i', long = "interval", default_value = "1")]
    interval: f64,
    
    /// Packet size (bytes)
    #[arg(short = 's', long = "size", default_value = "56")]
    size: usize,
    
    /// Timeout (seconds)
    #[arg(short = 'W', long = "timeout", default_value = "10")]
    timeout: f64,
    
    /// TTL (Time To Live)
    #[arg(short = 't', long = "ttl")]
    ttl: Option<u8>,
    
    /// Don't fragment
    #[arg(short = 'M', long = "dont-fragment")]
    dont_fragment: bool,
    
    /// Quiet output
    #[arg(short = 'q', long = "quiet")]
    quiet: bool,
    
    /// Verbose output
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// Numeric output only
    #[arg(short = 'n', long = "numeric")]
    numeric: bool,
    
    /// IPv4 only
    #[arg(short = '4', long = "ipv4")]
    ipv4: bool,
    
    /// IPv6 only
    #[arg(short = '6', long = "ipv6")]
    ipv6: bool,
    
    /// Source address
    #[arg(short = 'I', long = "interface")]
    interface: Option<String>,
    
    /// Flood ping (as fast as possible)
    #[arg(short = 'f', long = "flood")]
    flood: bool,
    
    /// Preload packets
    #[arg(short = 'l', long = "preload")]
    preload: Option<u32>,
    
    /// Show timestamps
    #[arg(short = 'D', long = "timestamps")]
    timestamps: bool,
    
    /// Audit mode
    #[arg(long = "audit")]
    audit: bool,
}

impl Ping {
    pub fn run(&self) -> Result<()> {
        // Resolve target address
        let target_addr = self.resolve_target()?;
        
        // Create socket
        let socket = self.create_socket(&target_addr)?;
        
        // Set socket options
        self.configure_socket(&socket)?;
        
        // Send/receive loop
        self.ping_loop(&socket, target_addr)
    }
    
    fn resolve_target(&self) -> Result<IpAddr> {
        if self.ipv4 {
            // Force IPv4
            let addrs: Vec<IpAddr> = std::net::ToSocketAddrs::to_socket_addrs(
                &format!("{}:0", self.host)
            )?.collect();
            
            for addr in addrs {
                if let IpAddr::V4(_) = addr {
                    return Ok(addr);
                }
            }
            return Err(anyhow::anyhow!("No IPv4 address found for {}", self.host));
        }
        
        if self.ipv6 {
            // Force IPv6
            let addrs: Vec<IpAddr> = std::net::ToSocketAddrs::to_socket_addrs(
                &format!("{}:0", self.host)
            )?.collect();
            
            for addr in addrs {
                if let IpAddr::V6(_) = addr {
                    return Ok(addr);
                }
            }
            return Err(anyhow::anyhow!("No IPv6 address found for {}", self.host));
        }
        
        // Try both
        let addrs: Vec<IpAddr> = std::net::ToSocketAddrs::to_socket_addrs(
            &format!("{}:0", self.host)
        )?.collect();
        
        addrs.into_iter().next()
            .ok_or_else(|| anyhow::anyhow!("Could not resolve {}", self.host))
    }
    
    fn create_socket(&self, target_addr: &IpAddr) -> Result<std::os::unix::io::RawFd> {
        let (domain, protocol) = match target_addr {
            IpAddr::V4(_) => (AddressFamily::Inet, nix::sys::socket::IpProto::Icmp),
            IpAddr::V6(_) => (AddressFamily::Inet6, nix::sys::socket::IpProto::Icmpv6),
        };
        
        let sock = socket::socket(
            domain,
            SockType::Raw,
            SockFlag::empty(),
            protocol,
        ).context("Failed to create raw socket")?;
        
        // Set receive timeout
        let timeout = TimeVal::new(
            self.timeout as i64,
            ((self.timeout % 1.0) * 1_000_000.0) as i64,
        );
        socket::setsockopt(&sock, sockopt::RcvTimeo, &timeout)?;
        
        Ok(sock)
    }
    
    fn configure_socket(&self, socket: &std::os::unix::io::RawFd) -> Result<()> {
        // Set TTL
        if let Some(ttl) = self.ttl {
            socket::setsockopt(socket, sockopt::IpTtl, &ttl)?;
        }
        
        // Set don't fragment
        if self.dont_fragment {
            socket::setsockopt(socket, sockopt::IpMtuDiscover, &nix::sys::socket::IpMtuDiscover::Do)?;
        }
        
        // Bind to interface
        if let Some(iface) = &self.interface {
            let ifindex = nix::net::if_::if_nametoindex(iface)?;
            socket::setsockopt(socket, sockopt::BindToDevice, iface.as_bytes())?;
        }
        
        Ok(())
    }
    
    fn ping_loop(&self, socket: &std::os::unix::io::RawFd, target_addr: IpAddr) -> Result<()> {
        let mut seq = 0u16;
        let mut sent = 0u64;
        let mut received = 0u64;
        let mut min_rtt = Duration::MAX;
        let mut max_rtt = Duration::MIN;
        let mut total_rtt = Duration::ZERO;
        
        let count = self.count.unwrap_or(u32::MAX);
        let interval = Duration::from_secs_f64(self.interval);
        let packet_size = self.size.max(8); // At least ICMP header
        
        let start_time = Instant::now();
        
        while sent < count as u64 {
            let send_time = Instant::now();
            
            // Build and send packet
            if self.send_packet(socket, target_addr, seq, packet_size)? {
                sent += 1;
            }
            
            // Wait for reply
            let timeout = Duration::from_secs_f64(self.timeout);
            let deadline = send_time + timeout;
            
            loop {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                
                // Set socket timeout
                let tv = TimeVal::new(
                    remaining.as_secs() as i64,
                    remaining.subsec_micros() as i64,
                );
                socket::setsockopt(socket, sockopt::RcvTimeo, &tv)?;
                
                // Try to receive
                let mut buf = vec![0u8; 4096];
                match socket::recv(*socket, &mut buf, MsgFlags::empty()) {
                    Ok(n) => {
                        let recv_time = Instant::now();
                        let rtt = recv_time.duration_since(send_time);
                        
                        if self.process_reply(&buf[..n], seq, rtt, &target_addr)? {
                            received += 1;
                            min_rtt = min_rtt.min(rtt);
                            max_rtt = max_rtt.max(rtt);
                            total_rtt += rtt;
                        }
                        break;
                    }
                    Err(nix::errno::Errno::EAGAIN) | Err(nix::errno::Errno::EWOULDBLOCK) => {
                        // Timeout
                        break;
                    }
                    Err(e) => {
                        if !self.quiet {
                            eprintln!("recv error: {}", e);
                        }
                        break;
                    }
                }
            }
            
            seq = seq.wrapping_add(1);
            
            // Wait for next interval
            if sent < count as u64 && !self.flood {
                let elapsed = send_time.elapsed();
                if elapsed < interval {
                    std::thread::sleep(interval - elapsed);
                }
            }
        }
        
        // Print statistics
        self.print_statistics(sent, received, min_rtt, max_rtt, total_rtt, start_time.elapsed());
        
        Ok(())
    }
    
    fn send_packet(&self, socket: &std::os::unix::io::RawFd, target_addr: IpAddr, seq: u16, size: usize) -> Result<bool> {
        let ident = std::process::id() as u16;
        
        match target_addr {
            IpAddr::V4(addr) => {
                // Build IPv4 ICMP packet
                let mut packet = vec![0u8; size];
                
                let icmp_packet = EchoRequestPacket::new(&mut packet)
                    .ok_or_else(|| anyhow::anyhow!("Packet too small"))?;
                
                icmp_packet.set_icmp_type(IcmpTypes::EchoRequest);
                icmp_packet.set_icmp_code(IcmpCode::new(0));
                icmp_packet.set_identifier(ident);
                icmp_packet.set_sequence_number(seq);
                
                // Fill payload with pattern
                let payload = icmp_packet.payload_mut();
                for (i, byte) in payload.iter_mut().enumerate() {
                    *byte = (i & 0xFF) as u8;
                }
                
                // Calculate checksum
                let checksum = util::checksum(icmp_packet.packet(), 0);
                icmp_packet.set_checksum(checksum);
                
                // Send
                let target = SocketAddr::new(IpAddr::V4(addr), 0);
                socket::sendto(*socket, icmp_packet.packet(), &target.into(), MsgFlags::empty())?;
            }
            IpAddr::V6(addr) => {
                // Build IPv6 ICMPv6 packet
                let mut packet = vec![0u8; size];
                
                let icmp_packet = Icmpv6EchoRequestPacket::new(&mut packet)
                    .ok_or_else(|| anyhow::anyhow!("Packet too small"))?;
                
                icmp_packet.set_icmpv6_type(Icmpv6Types::EchoRequest);
                icmp_packet.set_icmpv6_code(pnet::packet::icmpv6::Icmpv6Code::new(0));
                icmp_packet.set_identifier(ident);
                icmp_packet.set_sequence_number(seq);
                
                // Fill payload
                let payload = icmp_packet.payload_mut();
                for (i, byte) in payload.iter_mut().enumerate() {
                    *byte = (i & 0xFF) as u8;
                }
                
                // Calculate checksum (includes pseudo-header)
                // For simplicity, we'll skip the pseudo-header checksum here
                // Real implementation would need proper IPv6 checksum
                
                // Send
                let target = SocketAddr::new(IpAddr::V6(addr), 0);
                socket::sendto(*socket, icmp_packet.packet(), &target.into(), MsgFlags::empty())?;
            }
        }
        
        Ok(true)
    }
    
    fn process_reply(&self, buf: &[u8], expected_seq: u16, rtt: Duration, target_addr: &IpAddr) -> Result<bool> {
        // Parse reply
        match target_addr {
            IpAddr::V4(_) => {
                if buf.len() < 28 { // IPv4 header + ICMP header
                    return Ok(false);
                }
                
                // Skip IP header (20 bytes typically)
                let ip_header_len = (buf[0] & 0x0F) as usize * 4;
                if buf.len() < ip_header_len + 8 {
                    return Ok(false);
                }
                
                let icmp_buf = &buf[ip_header_len..];
                let icmp_packet = IcmpPacket::new(icmp_buf)
                    .ok_or_else(|| anyhow::anyhow!("Invalid ICMP packet"))?;
                
                // Check type
                if icmp_packet.get_icmp_type() != IcmpTypes::EchoReply {
                    if !self.quiet && self.verbose {
                        println!("Received ICMP type: {:?}", icmp_packet.get_icmp_type());
                    }
                    return Ok(false);
                }
                
                // Check identifier and sequence
                let echo = EchoRequestPacket::new(icmp_packet.packet())
                    .ok_or_else(|| anyhow::anyhow!("Invalid echo reply"))?;
                
                if echo.get_identifier() != std::process::id() as u16 {
                    return Ok(false);
                }
                
                if echo.get_sequence_number() != expected_seq {
                    return Ok(false);
                }
                
                // Print reply
                if !self.quiet {
                    let ttl = buf[8]; // TTL from IP header
                    println!("{} bytes from {}: icmp_seq={} ttl={} time={:.3} ms",
                        buf.len() - ip_header_len,
                        target_addr,
                        expected_seq,
                        ttl,
                        rtt.as_secs_f64() * 1000.0
                    );
                }
            }
            IpAddr::V6(_) => {
                // Similar for IPv6
                if buf.len() < 8 {
                    return Ok(false);
                }
                
                let icmp_packet = Icmpv6Packet::new(buf)
                    .ok_or_else(|| anyhow::anyhow!("Invalid ICMPv6 packet"))?;
                
                if icmp_packet.get_icmpv6_type() != Icmpv6Types::EchoReply {
                    return Ok(false);
                }
                
                let echo = Icmpv6EchoRequestPacket::new(icmp_packet.packet())
                    .ok_or_else(|| anyhow::anyhow!("Invalid echo reply"))?;
                
                if echo.get_identifier() != std::process::id() as u16 {
                    return Ok(false);
                }
                
                if echo.get_sequence_number() != expected_seq {
                    return Ok(false);
                }
                
                if !self.quiet {
                    println!("{} bytes from {}: icmp_seq={} time={:.3} ms",
                        buf.len(),
                        target_addr,
                        expected_seq,
                        rtt.as_secs_f64() * 1000.0
                    );
                }
            }
        }
        
        Ok(true)
    }
    
    fn print_statistics(
        &self,
        sent: u64,
        received: u64,
        min_rtt: Duration,
        max_rtt: Duration,
        total_rtt: Duration,
        total_time: Duration,
    ) {
        println!("\n--- {} ping statistics ---", self.host);
        println!("{} packets transmitted, {} received, {:.0}% packet loss, time {:.0}ms",
            sent,
            received,
            if sent > 0 { (sent - received) as f64 / sent as f64 * 100.0 } else { 0.0 },
            total_time.as_secs_f64() * 1000.0
        );
        
        if received > 0 {
            let avg_rtt = total_rtt / received as u32;
            println!("rtt min/avg/max/mdev = {:.3}/{:.3}/{:.3}/{:.3} ms",
                min_rtt.as_secs_f64() * 1000.0,
                avg_rtt.as_secs_f64() * 1000.0,
                max_rtt.as_secs_f64() * 1000.0,
                0.0 // mdev not calculated
            );
        }
    }
}