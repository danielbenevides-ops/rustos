//! Rust Network Driver
//!
//! A virtual ethernet network driver template demonstrating NetDeviceOps implementation.

#![no_std]
#![feature(allocator_api)]
#![feature(generic_const_exprs)]
#![feature(type_ascription)]
#![feature(never_type)]
#![feature(try_blocks)]
#![feature(asm_const)]
#![feature(asm_experimental_arch)]
#![feature(const_trait_impl)]
#![feature(const_mut_refs)]
#![feature(const_option)]
#![feature(const_ptr_write)]
#![feature(core_intrinsics)]
#![feature(lang_items)]
#![feature(linkage)]
#![feature(naked_functions)]
#![feature(panic_info_message)]
#![feature(ptr_metadata)]
#![feature(specialization)]
#![feature(strict_provenance)]
#![feature(unsized_locals)]
#![feature(untagged_unions)]

extern crate alloc;

use kernel::prelude::*;
use kernel::module::{Module, ModuleName, ThisModule};
use kernel::net::{
    NetDevice, NetDeviceOps, EthHeader, SkBuff, NetDeviceStats,
    PacketType, RxHandlerResult, NetdevFeatures, NetdevHwFeatures,
};
use kernel::sync::{Arc, Mutex, SpinLock};
use kernel::str::CStr;
use kernel::error::{Result, Error, ENOMEM, ENODEV, EOPNOTSUPP, EINVAL};
use kernel::types::ARef;
use kernel::init::PinInit;
use alloc::vec::Vec;
use alloc::boxed::Box;
use core::pin::Pin;
use core::ptr::NonNull;

module! {
    type: RustNetDriver,
    name: b"rust_net",
    author: b"Rust for Linux Developers",
    description: b"Rust virtual ethernet network driver",
    license: b"GPL v2",
}

/// Private data for the virtual network device
struct RustNetDevice {
    name: CString,
    mac_addr: [u8; 6],
    mtu: u16,
    flags: NetdevFeatures,
    hw_features: NetdevHwFeatures,
    stats: Mutex<NetDeviceStats>,
    peer: Mutex<Option<Arc<RustNetDevice>>>,
    rx_queue: Mutex<Vec<SkBuff>>,
    tx_queue: Mutex<Vec<SkBuff>>,
}

impl RustNetDevice {
    fn new(name: &CStr) -> Result<Self> {
        let mut mac = [0u8; 6];
        // Generate a random MAC address (locally administered)
        mac[0] = 0x02;
        get_random_bytes(&mut mac[1..]);

        Ok(Self {
            name: name.to_owned(),
            mac_addr: mac,
            mtu: 1500,
            flags: NetdevFeatures::empty(),
            hw_features: NetdevHwFeatures::empty(),
            stats: Mutex::new(NetDeviceStats::default()),
            peer: Mutex::new(None),
            rx_queue: Mutex::new(Vec::new()),
            tx_queue: Mutex::new(Vec::new()),
        })
    }

    fn set_peer(&self, peer: Arc<RustNetDevice>) {
        *self.peer.lock() = Some(peer);
    }

    fn enqueue_rx(&self, skb: SkBuff) {
        self.rx_queue.lock().push(skb);
    }

    fn dequeue_tx(&self) -> Option<SkBuff> {
        self.tx_queue.lock().pop()
    }

    fn schedule_rx(&self) {
        // In a real driver, this would schedule NAPI or tasklet
        // For virtual device, we just notify
    }
}

/// Network device operations
struct RustNetOps;

impl NetDeviceOps for RustNetOps {
    type Context = Arc<RustNetDevice>;

    fn open(dev: &NetDevice, _ctx: &Self::Context) -> Result {
        pr_info!("Rust net: {} opened\n", dev.name());
        dev.set_carrier_on();
        Ok(())
    }

    fn stop(dev: &NetDevice, _ctx: &Self::Context) -> Result {
        pr_info!("Rust net: {} stopped\n", dev.name());
        dev.set_carrier_off();
        Ok(())
    }

    fn start_xmit(
        dev: &NetDevice,
        ctx: &Self::Context,
        skb: SkBuff,
    ) -> Result<RxHandlerResult> {
        let mut stats = ctx.stats.lock();
        stats.tx_packets += 1;
        stats.tx_bytes += skb.len() as u64;

        // In a real driver, this would transmit to hardware
        // For virtual device, forward to peer
        if let Some(peer) = ctx.peer.lock().as_ref() {
            peer.enqueue_rx(skb);
            peer.schedule_rx();
        }

        Ok(RxHandlerResult::Consumed)
    }

    fn get_stats(dev: &NetDevice, ctx: &Self::Context) -> NetDeviceStats {
        *ctx.stats.lock()
    }

    fn set_mac_address(dev: &NetDevice, ctx: &Self::Context, addr: &[u8; 6]) -> Result {
        ctx.mac_addr = *addr;
        dev.set_mac_address(addr);
        Ok(())
    }

    fn set_mtu(dev: &NetDevice, _ctx: &Self::Context, mtu: u16) -> Result {
        if mtu < 68 || mtu > 65535 {
            return Err(EINVAL);
        }
        dev.set_mtu(mtu);
        Ok(())
    }

    fn set_features(dev: &NetDevice, _ctx: &Self::Context, features: NetdevFeatures) -> Result {
        dev.set_features(features);
        Ok(())
    }

    fn set_rx_mode(dev: &NetDevice, _ctx: &Self::Context) {
        // Configure multicast/promiscuous mode
    }

    fn do_ioctl(dev: &NetDevice, _ctx: &Self::Context, cmd: u32, _arg: usize) -> Result<i32> {
        match cmd {
            _ => Err(EOPNOTSUPP),
        }
    }
}

/// Main driver module
struct RustNetDriver {
    _dev: Pin<Box<NetDevice<RustNetOps>>>,
    _peer_dev: Option<Pin<Box<NetDevice<RustNetOps>>>>,
}

impl Module for RustNetDriver {
    fn init(name: &'static CStr, _module: &'static ThisModule) -> Result<Self> {
        pr_info!("Rust network driver: initializing\n");

        // Create primary virtual ethernet device
        let dev = NetDevice::new(
            name,
            RustNetOps,
            RustNetDevice::new(name)?,
        )?;

        // Set up device
        dev.set_mtu(1500);
        dev.set_mac_address(&dev.ctx().mac_addr);
        dev.set_features(NetdevFeatures::empty());

        // Register device
        dev.register()?;

        // Create peer device (veth pair)
        let peer_name = CString::try_from(format!("{}_peer", name.to_str()?))?;
        let peer_dev = NetDevice::new(
            &peer_name,
            RustNetOps,
            RustNetDevice::new(&peer_name)?,
        )?;

        peer_dev.set_mtu(1500);
        peer_dev.set_mac_address(&peer_dev.ctx().mac_addr);
        peer_dev.set_features(NetdevFeatures::empty());

        // Link the pair
        dev.ctx().set_peer(peer_dev.ctx().clone());
        peer_dev.ctx().set_peer(dev.ctx().clone());

        peer_dev.register()?;

        Ok(Self {
            _dev: dev,
            _peer_dev: Some(peer_dev),
        })
    }
}

impl Drop for RustNetDriver {
    fn drop(&mut self) {
        pr_info!("Rust network driver: exiting\n");
    }
}

fn get_random_bytes(buf: &mut [u8]) {
    use kernel::random::get_random_bytes;
    get_random_bytes(buf);
}

#[cfg(test)]
mod tests {
    use kernel::test::TestCase;

    #[kernel_test]
    fn test_net_basic() {
        assert!(true);
    }
}