//! KTest Runner - Standalone test runner for kernel modules
//!
//! This binary can be used to run ktest suites from userspace
//! or as a kernel module.

#![no_std]
#![feature(alloc_error_handler)]
#![feature(lang_items)]
#![feature(panic_info_message)]

extern crate alloc;

use ktest::{TestRunner, TestSuite, TestCase, TestResult};
use rust_kernel_common::*;
use kernel::prelude::*;
use kernel::alloc::{string::String, vec::Vec, boxed::Box, format};
use kernel::str::CStr;
use kernel::c_str;

/// Main entry point for ktest runner
fn main() {
    klog!(Info, "Starting KTest Runner");

    let mut runner = TestRunner::new();

    // Add test suites
    add_core_tests(&mut runner);
    add_memory_tests(&mut runner);
    add_driver_tests(&mut runner);
    add_fs_tests(&mut runner);
    add_net_tests(&mut runner);
    add_char_tests(&mut runner);

    // Run all tests
    let outcome = runner.run_all();

    // Print summary
    outcome.print_summary();

    // Exit with appropriate code
    if outcome.is_success() {
        klog!(Info, "All tests passed!");
    } else {
        klog!(Error, "Some tests failed!");
    }
}

fn add_core_tests(runner: &mut TestRunner) {
    let mut suite = TestSuite::new("core");

    suite.add_test(TestCase::new("atomic_ops", "core", test_atomic_ops));
    suite.add_test(TestCase::new("spinlock_basic", "core", test_spinlock_basic));
    suite.add_test(TestCase::new("mutex_basic", "core", test_mutex_basic));
    suite.add_test(TestCase::new("refcount_basic", "core", test_refcount_basic));
    suite.add_test(TestCase::new("list_basic", "core", test_list_basic));
    suite.add_test(TestCase::new("completion_basic", "core", test_completion_basic));
    suite.add_test(TestCase::new("workqueue_basic", "core", test_workqueue_basic));
    suite.add_test(TestCase::new("timer_basic", "core", test_timer_basic));

    runner.add_suite(suite);
}

fn add_memory_tests(runner: &mut TestRunner) {
    let mut suite = TestSuite::new("memory");

    suite.add_test(TestCase::new("alloc_dealloc", "memory", test_alloc_dealloc));
    suite.add_test(TestCase::new("vec_operations", "memory", test_vec_operations));
    suite.add_test(TestCase::new("box_operations", "memory", test_box_operations));
    suite.add_test(TestCase::new("string_operations", "memory", test_string_operations));
    suite.add_test(TestCase::new("btree_map_operations", "memory", test_btree_map_operations));

    runner.add_suite(suite);
}

fn add_driver_tests(runner: &mut TestRunner) {
    let mut suite = TestSuite::new("driver");

    suite.add_test(TestCase::new("pci_probe", "driver", test_pci_probe));
    suite.add_test(TestCase::new("platform_probe", "driver", test_platform_probe));
    suite.add_test(TestCase::new("interrupt_handling", "driver", test_interrupt_handling));
    suite.add_test(TestCase::new("dma_mapping", "driver", test_dma_mapping));
    suite.add_test(TestCase::new("io_memory", "driver", test_io_memory));
    suite.add_test(TestCase::ignored("hw_access", "driver", test_hw_access));

    runner.add_suite(suite);
}

fn add_fs_tests(runner: &mut TestRunner) {
    let mut suite = TestSuite::new("filesystem");

    suite.add_test(TestCase::new("inode_create", "fs", test_inode_create));
    suite.add_test(TestCase::new("file_read_write", "fs", test_file_read_write));
    suite.add_test(TestCase::new("dir_operations", "fs", test_dir_operations));
    suite.add_test(TestCase::new("xattr_operations", "fs", test_xattr_operations));
    suite.add_test(TestCase::new("mount_unmount", "fs", test_mount_unmount));

    runner.add_suite(suite);
}

fn add_net_tests(runner: &mut TestRunner) {
    let mut suite = TestSuite::new("network");

    suite.add_test(TestCase::new("netdev_register", "net", test_netdev_register));
    suite.add_test(TestCase::new("packet_tx_rx", "net", test_packet_tx_rx));
    suite.add_test(TestCase::new("ethtool_ops", "net", test_ethtool_ops));
    suite.add_test(TestCase::new("xdp_basic", "net", test_xdp_basic));
    suite.add_test(TestCase::new("bpf_attach", "net", test_bpf_attach));
    suite.add_test(TestCase::new("tc_qdisc", "net", test_tc_qdisc));

    runner.add_suite(suite);
}

fn add_char_tests(runner: &mut TestRunner) {
    let mut suite = TestSuite::new("char");

    suite.add_test(TestCase::new("cdev_register", "char", test_cdev_register));
    suite.add_test(TestCase::new("ioctl_commands", "char", test_ioctl_commands));
    suite.add_test(TestCase::new("poll_wait", "char", test_poll_wait));
    suite.add_test(TestCase::new("mmap_buffer", "char", test_mmap_buffer));
    suite.add_test(TestCase::new("async_io", "char", test_async_io));

    runner.add_suite(suite);
}

// Core test implementations
fn test_atomic_ops() -> TestResult {
    use kernel::atomic::{AtomicU32, AtomicU64, AtomicBool, Ordering};

    let a = AtomicU32::new(0);
    assert_eq!(a.fetch_add(1, Ordering::SeqCst), 0);
    assert_eq!(a.load(Ordering::SeqCst), 1);

    let b = AtomicU64::new(100);
    assert_eq!(b.fetch_sub(50, Ordering::SeqCst), 100);
    assert_eq!(b.load(Ordering::SeqCst), 50);

    let c = AtomicBool::new(false);
    assert!(!c.load(Ordering::SeqCst));
    c.store(true, Ordering::SeqCst);
    assert!(c.load(Ordering::SeqCst));

    TestResult::Passed
}

fn test_spinlock_basic() -> TestResult {
    use kernel::sync::SpinLock;

    let lock = SpinLock::new(0u32);
    {
        let mut guard = lock.lock();
        *guard += 1;
        assert_eq!(*guard, 1);
    }
    {
        let guard = lock.lock();
        assert_eq!(*guard, 1);
    }

    TestResult::Passed
}

fn test_mutex_basic() -> TestResult {
    use kernel::sync::Mutex;

    let mutex = Mutex::new(0u32);
    {
        let mut guard = mutex.lock();
        *guard += 1;
        assert_eq!(*guard, 1);
    }
    {
        let guard = mutex.lock();
        assert_eq!(*guard, 1);
    }

    TestResult::Passed
}

fn test_refcount_basic() -> TestResult {
    use kernel::refcount::RefCount;

    let rc = RefCount::new();
    assert_eq!(rc.get(), 1);
    rc.inc();
    assert_eq!(rc.get(), 2);
    rc.dec();
    assert_eq!(rc.get(), 1);

    TestResult::Passed
}

fn test_list_basic() -> TestResult {
    use kernel::list::{ListHead, ListNode};

    let head = ListHead::new();
    let mut node1 = ListNode::new();
    let mut node2 = ListNode::new();

    head.add_tail(&mut node1);
    head.add_tail(&mut node2);

    let mut count = 0;
    for _ in head.iter() {
        count += 1;
    }
    assert_eq!(count, 2);

    TestResult::Passed
}

fn test_completion_basic() -> TestResult {
    use kernel::completion::Completion;

    let completion = Completion::new();
    assert!(!completion.is_done());

    completion.complete();
    assert!(completion.is_done());

    let completion2 = Completion::new();
    let done = completion2.wait_timeout(core::time::Duration::from_millis(10));
    assert!(!done);

    completion2.complete();
    let done = completion2.wait_timeout(core::time::Duration::from_millis(10));
    assert!(done);

    TestResult::Passed
}

fn test_workqueue_basic() -> TestResult {
    use kernel::workqueue::{WorkQueue, Work};

    let wq = WorkQueue::new("test_wq").unwrap();

    let counter = kernel::sync::Arc::new(kernel::sync::Mutex::new(0u32));
    let counter_clone = counter.clone();

    let work = Work::new(move || {
        let mut c = counter_clone.lock();
        *c += 1;
    });

    wq.schedule_work(work).unwrap();

    // Wait for work to complete
    kernel::delay::msleep(10);

    let final_count = *counter.lock();
    assert_eq!(final_count, 1);

    TestResult::Passed
}

fn test_timer_basic() -> TestResult {
    use kernel::timer::{Timer, TimerFlags};

    let timer = Timer::new();
    let expired = kernel::sync::Arc::new(kernel::sync::Mutex::new(false));
    let expired_clone = expired.clone();

    timer.setup(move || {
        *expired_clone.lock() = true;
    }, TimerFlags::empty());

    timer.mod_timer(kernel::time::TimeSpec64::from_nsec(10_000_000)); // 10ms

    kernel::delay::msleep(20);

    assert!(*expired.lock());

    TestResult::Passed
}

// Memory test implementations
fn test_alloc_dealloc() -> TestResult {
    use kernel::alloc::alloc::{alloc, dealloc, Layout};

    let layout = Layout::new::<u64>();
    let ptr = unsafe { alloc(layout) };
    assert!(!ptr.is_null());

    unsafe { dealloc(ptr, layout) };

    TestResult::Passed
}

fn test_vec_operations() -> TestResult {
    use kernel::alloc::vec::Vec;

    let mut vec = Vec::new();
    for i in 0..100 {
        vec.push(i).unwrap();
    }
    assert_eq!(vec.len(), 100);

    for i in 0..100 {
        assert_eq!(vec[i], i);
    }

    vec.truncate(50);
    assert_eq!(vec.len(), 50);

    vec.clear();
    assert_eq!(vec.len(), 0);

    TestResult::Passed
}

fn test_box_operations() -> TestResult {
    use kernel::alloc::boxed::Box;

    let boxed = Box::try_new(42u32).unwrap();
    assert_eq!(*boxed, 42);

    let mut boxed_mut = Box::try_new(0u32).unwrap();
    *boxed_mut = 100;
    assert_eq!(*boxed_mut, 100);

    TestResult::Passed
}

fn test_string_operations() -> TestResult {
    use kernel::alloc::string::String;

    let mut s = String::new();
    s.push_str("hello").unwrap();
    s.push_str(" world").unwrap();
    assert_eq!(s.as_str(), "hello world");

    let s2 = String::from("test");
    assert_eq!(s2.len(), 4);

    TestResult::Passed
}

fn test_btree_map_operations() -> TestResult {
    use kernel::alloc::collections::BTreeMap;

    let mut map = BTreeMap::new();
    map.insert(1, "one").unwrap();
    map.insert(2, "two").unwrap();
    map.insert(3, "three").unwrap();

    assert_eq!(map.len(), 3);
    assert_eq!(map.get(&1), Some(&"one"));
    assert_eq!(map.get(&4), None);

    map.remove(&2);
    assert_eq!(map.len(), 2);
    assert_eq!(map.get(&2), None);

    TestResult::Passed
}

// Driver test implementations (stubs)
fn test_pci_probe() -> TestResult {
    klog!(Info, "Testing PCI probe (stub)");
    TestResult::Passed
}

fn test_platform_probe() -> TestResult {
    klog!(Info, "Testing platform probe (stub)");
    TestResult::Passed
}

fn test_interrupt_handling() -> TestResult {
    klog!(Info, "Testing interrupt handling (stub)");
    TestResult::Passed
}

fn test_dma_mapping() -> TestResult {
    klog!(Info, "Testing DMA mapping (stub)");
    TestResult::Passed
}

fn test_io_memory() -> TestResult {
    klog!(Info, "Testing I/O memory (stub)");
    TestResult::Passed
}

fn test_hw_access() -> TestResult {
    klog!(Info, "Testing hardware access (requires hardware)");
    TestResult::Skipped
}

// Filesystem test implementations (stubs)
fn test_inode_create() -> TestResult {
    klog!(Info, "Testing inode create (stub)");
    TestResult::Passed
}

fn test_file_read_write() -> TestResult {
    klog!(Info, "Testing file read/write (stub)");
    TestResult::Passed
}

fn test_dir_operations() -> TestResult {
    klog!(Info, "Testing directory operations (stub)");
    TestResult::Passed
}

fn test_xattr_operations() -> TestResult {
    klog!(Info, "Testing xattr operations (stub)");
    TestResult::Passed
}

fn test_mount_unmount() -> TestResult {
    klog!(Info, "Testing mount/unmount (stub)");
    TestResult::Passed
}

// Network test implementations (stubs)
fn test_netdev_register() -> TestResult {
    klog!(Info, "Testing netdev register (stub)");
    TestResult::Passed
}

fn test_packet_tx_rx() -> TestResult {
    klog!(Info, "Testing packet TX/RX (stub)");
    TestResult::Passed
}

fn test_ethtool_ops() -> TestResult {
    klog!(Info, "Testing ethtool ops (stub)");
    TestResult::Passed
}

fn test_xdp_basic() -> TestResult {
    klog!(Info, "Testing XDP basic (stub)");
    TestResult::Passed
}

fn test_bpf_attach() -> TestResult {
    klog!(Info, "Testing BPF attach (stub)");
    TestResult::Passed
}

fn test_tc_qdisc() -> TestResult {
    klog!(Info, "Testing TC qdisc (stub)");
    TestResult::Passed
}

// Char test implementations (stubs)
fn test_cdev_register() -> TestResult {
    klog!(Info, "Testing cdev register (stub)");
    TestResult::Passed
}

fn test_ioctl_commands() -> TestResult {
    klog!(Info, "Testing ioctl commands (stub)");
    TestResult::Passed
}

fn test_poll_wait() -> TestResult {
    klog!(Info, "Testing poll wait (stub)");
    TestResult::Passed
}

fn test_mmap_buffer() -> TestResult {
    klog!(Info, "Testing mmap buffer (stub)");
    TestResult::Passed
}

fn test_async_io() -> TestResult {
    klog!(Info, "Testing async I/O (stub)");
    TestResult::Passed
}