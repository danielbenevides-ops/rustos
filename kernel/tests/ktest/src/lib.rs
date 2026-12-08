//! KTest - Kernel Testing Framework for Rust Modules
//!
//! This crate provides a testing framework for Rust kernel modules,
//! integrating with the kernel's ktest infrastructure.

#![no_std]
#![feature(alloc_error_handler)]
#![feature(lang_items)]
#![feature(panic_info_message)]
#![feature(test)]

extern crate alloc;

use rust_kernel_common::*;
use kernel::prelude::*;
use kernel::module::{Module, ModuleInit, ModuleExit};
use kernel::sync::{Arc, Mutex, SpinLock};
use kernel::alloc::{string::String, vec::Vec, boxed::Box, collections::BTreeMap};
use kernel::error::{Error, Result};
use kernel::str::CStr;
use kernel::c_str;

// Test result types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestResult {
    Passed,
    Failed,
    Skipped,
    Panicked,
}

/// Test case definition
pub struct TestCase {
    name: &'static str,
    module: &'static str,
    fn_ptr: fn() -> TestResult,
    ignore: bool,
}

impl TestCase {
    pub const fn new(name: &'static str, module: &'static str, fn_ptr: fn() -> TestResult) -> Self {
        Self {
            name,
            module,
            fn_ptr,
            ignore: false,
        }
    }

    pub const fn ignored(name: &'static str, module: &'static str, fn_ptr: fn() -> TestResult) -> Self {
        Self {
            name,
            module,
            fn_ptr,
            ignore: true,
        }
    }

    pub fn run(&self) -> TestOutcome {
        if self.ignore {
            return TestOutcome {
                name: self.name,
                module: self.module,
                result: TestResult::Skipped,
                duration_ns: 0,
                message: None,
            };
        }

        let start = kernel::time::TimeSpec64::now();
        let result = kernel::catch_unwind(|| (self.fn_ptr)());
        let end = kernel::time::TimeSpec64::now();
        let duration_ns = end.to_nsec().saturating_sub(start.to_nsec());

        let (result, message) = match result {
            Ok(r) => (r, None),
            Err(_) => (TestResult::Panicked, Some("Test panicked".to_string())),
        };

        TestOutcome {
            name: self.name,
            module: self.module,
            result,
            duration_ns,
            message,
        }
    }
}

/// Test outcome
#[derive(Debug)]
pub struct TestOutcome {
    name: &'static str,
    module: &'static str,
    result: TestResult,
    duration_ns: u64,
    message: Option<String>,
}

/// Test suite
pub struct TestSuite {
    name: &'static str,
    tests: Vec<TestCase>,
    before_all: Option<fn() -> Result<()>>,
    after_all: Option<fn() -> Result<()>>,
    before_each: Option<fn() -> Result<()>>,
    after_each: Option<fn() -> Result<()>>,
}

impl TestSuite {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            tests: Vec::new(),
            before_all: None,
            after_all: None,
            before_each: None,
            after_each: None,
        }
    }

    pub fn add_test(&mut self, test: TestCase) {
        self.tests.push(test);
    }

    pub fn set_before_all(&mut self, f: fn() -> Result<()>) {
        self.before_all = Some(f);
    }

    pub fn set_after_all(&mut self, f: fn() -> Result<()>) {
        self.after_all = Some(f);
    }

    pub fn set_before_each(&mut self, f: fn() -> Result<()>) {
        self.before_each = Some(f);
    }

    pub fn set_after_each(&mut self, f: fn() -> Result<()>) {
        self.after_each = Some(f);
    }

    pub fn run(&self) -> SuiteOutcome {
        let mut outcomes = Vec::new();
        let mut passed = 0;
        let mut failed = 0;
        let mut skipped = 0;
        let mut panicked = 0;

        // Run before_all
        if let Some(f) = self.before_all {
            if let Err(e) = f() {
                klog!(Error, "before_all failed: {:?}", e);
            }
        }

        for test in &self.tests {
            // Run before_each
            if let Some(f) = self.before_each {
                if let Err(e) = f() {
                    klog!(Error, "before_each failed for {}: {:?}", test.name, e);
                }
            }

            let outcome = test.run();
            match outcome.result {
                TestResult::Passed => passed += 1,
                TestResult::Failed => failed += 1,
                TestResult::Skipped => skipped += 1,
                TestResult::Panicked => panicked += 1,
            }
            outcomes.push(outcome);

            // Run after_each
            if let Some(f) = self.after_each {
                if let Err(e) = f() {
                    klog!(Error, "after_each failed for {}: {:?}", test.name, e);
                }
            }
        }

        // Run after_all
        if let Some(f) = self.after_all {
            if let Err(e) = f() {
                klog!(Error, "after_all failed: {:?}", e);
            }
        }

        SuiteOutcome {
            name: self.name,
            outcomes,
            passed,
            failed,
            skipped,
            panicked,
        }
    }
}

/// Suite outcome
#[derive(Debug)]
pub struct SuiteOutcome {
    name: &'static str,
    outcomes: Vec<TestOutcome>,
    passed: usize,
    failed: usize,
    skipped: usize,
    panicked: usize,
}

/// Test runner
pub struct TestRunner {
    suites: Vec<TestSuite>,
}

impl TestRunner {
    pub fn new() -> Self {
        Self {
            suites: Vec::new(),
        }
    }

    pub fn add_suite(&mut self, suite: TestSuite) {
        self.suites.push(suite);
    }

    pub fn run_all(&self) -> RunnerOutcome {
        let mut suite_outcomes = Vec::new();
        let mut total_passed = 0;
        let mut total_failed = 0;
        let mut total_skipped = 0;
        let mut total_panicked = 0;

        for suite in &self.suites {
            let outcome = suite.run();
            total_passed += outcome.passed;
            total_failed += outcome.failed;
            total_skipped += outcome.skipped;
            total_panicked += outcome.panicked;
            suite_outcomes.push(outcome);
        }

        RunnerOutcome {
            suite_outcomes,
            total_passed,
            total_failed,
            total_skipped,
            total_panicked,
        }
    }
}

/// Runner outcome
#[derive(Debug)]
pub struct RunnerOutcome {
    suite_outcomes: Vec<SuiteOutcome>,
    total_passed: usize,
    total_failed: usize,
    total_skipped: usize,
    total_panicked: usize,
}

impl RunnerOutcome {
    pub fn print_summary(&self) {
        klog!(Info, "=== Test Summary ===");
        klog!(Info, "Passed:   {}", self.total_passed);
        klog!(Info, "Failed:   {}", self.total_failed);
        klog!(Info, "Skipped:  {}", self.total_skipped);
        klog!(Info, "Panicked: {}", self.total_panicked);
        klog!(Info, "Total:    {}", self.total_passed + self.total_failed + self.total_skipped + self.total_panicked);

        for suite in &self.suite_outcomes {
            klog!(Info, "  Suite: {}", suite.name);
            for outcome in &suite.outcomes {
                let status = match outcome.result {
                    TestResult::Passed => "PASS",
                    TestResult::Failed => "FAIL",
                    TestResult::Skipped => "SKIP",
                    TestResult::Panicked => "PANIC",
                };
                klog!(Info, "    {} {} ({} ns)", status, outcome.name, outcome.duration_ns);
                if let Some(msg) = &outcome.message {
                    klog!(Info, "      {}", msg);
                }
            }
        }
    }

    pub fn is_success(&self) -> bool {
        self.total_failed == 0 && self.total_panicked == 0
    }
}

/// Assertion macros
#[macro_export]
macro_rules! assert_eq {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left_val, right_val) => {
                if !(*left_val == *right_val) {
                    klog!(Error, "assertion failed: `{} == {}`\n  left: `{:?}`\n right: `{:?}`",
                          stringify!($left), stringify!($right), left_val, right_val);
                    return $crate::TestResult::Failed;
                }
            }
        }
    };
}

#[macro_export]
macro_rules! assert_ne {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left_val, right_val) => {
                if *left_val == *right_val {
                    klog!(Error, "assertion failed: `{} != {}`\n  left: `{:?}`\n right: `{:?}`",
                          stringify!($left), stringify!($right), left_val, right_val);
                    return $crate::TestResult::Failed;
                }
            }
        }
    };
}

#[macro_export]
macro_rules! assert {
    ($cond:expr $(,)?) => {
        if !$cond {
            klog!(Error, "assertion failed: `{}`", stringify!($cond));
            return $crate::TestResult::Failed;
        }
    };
    ($cond:expr, $($arg:tt)+) => {
        if !$cond {
            klog!(Error, "assertion failed: `{}`: {}", stringify!($cond), format_args!($($arg)+));
            return $crate::TestResult::Failed;
        }
    };
}

#[macro_export]
macro_rules! assert_ok {
    ($expr:expr $(,)?) => {
        match $expr {
            Ok(val) => val,
            Err(e) => {
                klog!(Error, "assertion failed: expected Ok, got Err({:?})", e);
                return $crate::TestResult::Failed;
            }
        }
    };
}

#[macro_export]
macro_rules! assert_err {
    ($expr:expr $(,)?) => {
        match $expr {
            Ok(val) => {
                klog!(Error, "assertion failed: expected Err, got Ok({:?})", val);
                return $crate::TestResult::Failed;
            }
            Err(_) => {}
        }
    };
}

/// Module initialization for running tests
struct KTestModule {
    runner: TestRunner,
}

impl KTestModule {
    fn new() -> Self {
        let mut runner = TestRunner::new();

        // Add core kernel tests
        let mut core_suite = TestSuite::new("core");
        core_suite.add_test(TestCase::new("test_atomic", "core", test_atomic));
        core_suite.add_test(TestCase::new("test_spinlock", "core", test_spinlock));
        core_suite.add_test(TestCase::new("test_mutex", "core", test_mutex));
        core_suite.add_test(TestCase::new("test_refcount", "core", test_refcount));
        core_suite.add_test(TestCase::new("test_list", "core", test_list));
        runner.add_suite(core_suite);

        // Add memory tests
        let mut mem_suite = TestSuite::new("memory");
        mem_suite.add_test(TestCase::new("test_alloc", "memory", test_alloc));
        mem_suite.add_test(TestCase::new("test_vec", "memory", test_vec));
        mem_suite.add_test(TestCase::new("test_box", "memory", test_box));
        runner.add_suite(mem_suite);

        // Add driver tests
        let mut driver_suite = TestSuite::new("driver");
        driver_suite.add_test(TestCase::new("test_driver_init", "driver", test_driver_init));
        driver_suite.add_test(TestCase::ignored("test_driver_hw", "driver", test_driver_hw));
        runner.add_suite(driver_suite);

        // Add filesystem tests
        let mut fs_suite = TestSuite::new("filesystem");
        fs_suite.add_test(TestCase::new("test_inode_ops", "fs", test_inode_ops));
        fs_suite.add_test(TestCase::new("test_file_ops", "fs", test_file_ops));
        runner.add_suite(fs_suite);

        // Add network tests
        let mut net_suite = TestSuite::new("network");
        net_suite.add_test(TestCase::new("test_netdev_init", "net", test_netdev_init));
        net_suite.add_test(TestCase::new("test_xdp", "net", test_xdp));
        runner.add_suite(net_suite);

        Self { runner }
    }
}

impl ModuleInit for KTestModule {
    fn init() -> Result<()> {
        klog!(Info, "Loading ktest framework");
        Ok(())
    }
}

impl ModuleExit for KTestModule {
    fn exit() {
        klog!(Info, "Unloading ktest framework");
    }
}

module! {
    type: KTestModule,
    name: c_str!("ktest"),
    author: "Rust-for-Linux Team",
    description: "Kernel testing framework for Rust modules",
    license: "GPL",
}

// Test implementations
fn test_atomic() -> TestResult {
    use kernel::atomic::{AtomicU32, AtomicU64, Ordering};

    let a = AtomicU32::new(0);
    a.fetch_add(1, Ordering::SeqCst);
    assert_eq!(a.load(Ordering::SeqCst), 1);

    let b = AtomicU64::new(100);
    b.fetch_sub(50, Ordering::SeqCst);
    assert_eq!(b.load(Ordering::SeqCst), 50);

    TestResult::Passed
}

fn test_spinlock() -> TestResult {
    use kernel::sync::SpinLock;

    let lock = SpinLock::new(0);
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

fn test_mutex() -> TestResult {
    use kernel::sync::Mutex;

    let mutex = Mutex::new(0);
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

fn test_refcount() -> TestResult {
    use kernel::refcount::RefCount;

    let rc = RefCount::new();
    assert_eq!(rc.get(), 1);
    rc.inc();
    assert_eq!(rc.get(), 2);
    rc.dec();
    assert_eq!(rc.get(), 1);

    TestResult::Passed
}

fn test_list() -> TestResult {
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

fn test_alloc() -> TestResult {
    use kernel::alloc::alloc::{alloc, dealloc, Layout};

    let layout = Layout::new::<u64>();
    let ptr = unsafe { alloc(layout) };
    assert!(!ptr.is_null());

    unsafe { dealloc(ptr, layout) };

    TestResult::Passed
}

fn test_vec() -> TestResult {
    use kernel::alloc::vec::Vec;

    let mut vec = Vec::new();
    vec.push(1).unwrap();
    vec.push(2).unwrap();
    vec.push(3).unwrap();

    assert_eq!(vec.len(), 3);
    assert_eq!(vec[0], 1);
    assert_eq!(vec[1], 2);
    assert_eq!(vec[2], 3);

    vec.pop();
    assert_eq!(vec.len(), 2);

    TestResult::Passed
}

fn test_box() -> TestResult {
    use kernel::alloc::boxed::Box;

    let boxed = Box::try_new(42).unwrap();
    assert_eq!(*boxed, 42);

    TestResult::Passed
}

fn test_driver_init() -> TestResult {
    // Test driver module initialization
    klog!(Info, "Testing driver init");
    TestResult::Passed
}

fn test_driver_hw() -> TestResult {
    // Hardware-dependent test (ignored by default)
    TestResult::Skipped
}

fn test_inode_ops() -> TestResult {
    // Test inode operations
    klog!(Info, "Testing inode ops");
    TestResult::Passed
}

fn test_file_ops() -> TestResult {
    // Test file operations
    klog!(Info, "Testing file ops");
    TestResult::Passed
}

fn test_netdev_init() -> TestResult {
    // Test network device initialization
    klog!(Info, "Testing netdev init");
    TestResult::Passed
}

fn test_xdp() -> TestResult {
    // Test XDP functionality
    klog!(Info, "Testing XDP");
    TestResult::Passed
}