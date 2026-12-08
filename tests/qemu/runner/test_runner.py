#!/usr/bin/env python3
"""
QEMU Test Automation Runner for RustOS
Works on Windows host with QEMU
"""

import argparse
import asyncio
import json
import logging
import os
import signal
import subprocess
import sys
import time
import uuid
from dataclasses import dataclass, asdict, field
from datetime import datetime
from pathlib import Path
from typing import Dict, List, Optional, Any
from concurrent.futures import ThreadPoolExecutor, as_completed
import threading
import yaml

# Add scripts to path
sys.path.insert(0, str(Path(__file__).parent.parent / "scripts"))

from boot.boot_manager import BootManager
from services.service_checker import ServiceChecker
from network.network_tester import NetworkTester
from packages.package_tester import PackageTester
from capture.capture_manager import CaptureManager
from logs.log_collector import LogCollector
from benchmark.benchmark_runner import BenchmarkRunner


@dataclass
class TestResult:
    """Result of a single test"""
    name: str
    passed: bool
    duration: float
    details: Dict[str, Any] = field(default_factory=dict)
    error: Optional[str] = None
    artifacts: List[str] = field(default_factory=list)


@dataclass
class VMTestResult:
    """Complete test results for a VM"""
    vm_id: str
    arch: str
    firmware: str
    test_results: List[TestResult] = field(default_factory=list)
    start_time: float = 0
    end_time: float = 0
    artifacts_dir: str = ""

    @property
    def duration(self) -> float:
        return self.end_time - self.start_time

    @property
    def passed(self) -> bool:
        return all(r.passed for r in self.test_results)

    @property
    def failed_tests(self) -> List[TestResult]:
        return [r for r in self.test_results if not r.passed]


@dataclass
class TestConfig:
    """Test configuration loaded from YAML"""
    qemu: Dict[str, Any]
    test: Dict[str, Any]
    services: Dict[str, Any]
    network: Dict[str, Any]
    packages: Dict[str, Any]
    benchmark: Dict[str, Any]
    ci: Dict[str, Any]
    logging: Dict[str, Any]


class QEMUTestRunner:
    """Main test runner orchestrating all tests"""

    def __init__(self, config_path: str):
        self.config = self._load_config(config_path)
        self.setup_logging()
        self.logger = logging.getLogger(__name__)
        self.results: List[VMTestResult] = []
        self.capture_manager = CaptureManager(self.config)
        self.log_collector = LogCollector(self.config)
        self.benchmark_runner = BenchmarkRunner(self.config)
        self._shutdown = False
        signal.signal(signal.SIGINT, self._signal_handler)
        signal.signal(signal.SIGTERM, self._signal_handler)

    def _signal_handler(self, signum, frame):
        self.logger.warning(f"Received signal {signum}, initiating shutdown...")
        self._shutdown = True

    def _load_config(self, config_path: str) -> TestConfig:
        with open(config_path, 'r') as f:
            data = yaml.safe_load(f)
        return TestConfig(**data)

    def setup_logging(self):
        log_config = self.config.logging
        level = getattr(logging, log_config.get('level', 'INFO'))
        fmt = log_config.get('format', 'json')

        handlers = []
        for output in log_config.get('output', ['console']):
            if output == 'console':
                handlers.append(logging.StreamHandler(sys.stdout))
            elif output.startswith('file:'):
                log_file = output[5:].replace('{{timestamp}}', datetime.now().strftime('%Y%m%d_%H%M%S'))
                Path(log_file).parent.mkdir(parents=True, exist_ok=True)
                handlers.append(logging.FileHandler(log_file))

        if fmt == 'json':
            class JSONFormatter(logging.Formatter):
                def format(self, record):
                    return json.dumps({
                        'timestamp': datetime.fromtimestamp(record.created).isoformat(),
                        'level': record.levelname,
                        'logger': record.name,
                        'message': record.getMessage(),
                        'module': record.module,
                        'line': record.lineno
                    })
            formatter = JSONFormatter()
        else:
            formatter = logging.Formatter('%(asctime)s - %(name)s - %(levelname)s - %(message)s')

        for h in handlers:
            h.setFormatter(formatter)

        logging.basicConfig(level=level, handlers=handlers, force=True)

    def run_tests(self, arch: str = "x86_64", firmware: str = "bios",
                  tests: Optional[List[str]] = None, parallel: bool = False) -> List[VMTestResult]:
        """Run tests for specified architecture and firmware"""

        if parallel and self.config.test.parallel.enabled:
            return self._run_parallel(arch, firmware, tests)
        else:
            return self._run_sequential(arch, firmware, tests)

    def _run_sequential(self, arch: str, firmware: str,
                        tests: Optional[List[str]] = None) -> List[VMTestResult]:
        """Run tests sequentially"""
        vm_id = f"{arch}-{firmware}-{uuid.uuid4().hex[:8]}"
        artifacts_dir = Path(self.config.test.artifacts.base_dir) / vm_id
        artifacts_dir.mkdir(parents=True, exist_ok=True)

        result = VMTestResult(
            vm_id=vm_id,
            arch=arch,
            firmware=firmware,
            start_time=time.time(),
            artifacts_dir=str(artifacts_dir)
        )

        self.logger.info(f"Starting test run for VM: {vm_id}")

        try:
            # Initialize components
            boot_mgr = BootManager(self.config, arch, firmware, vm_id, artifacts_dir)
            service_checker = ServiceChecker(self.config, vm_id, artifacts_dir)
            network_tester = NetworkTester(self.config, vm_id, artifacts_dir)
            package_tester = PackageTester(self.config, vm_id, artifacts_dir)

            # Start capture
            self.capture_manager.start_capture(vm_id, artifacts_dir)

            # Run boot test
            if not tests or 'boot' in tests:
                boot_result = self._run_boot_test(boot_mgr, vm_id, artifacts_dir)
                result.test_results.append(boot_result)
                if not boot_result.passed:
                    self._handle_failure(vm_id, artifacts_dir, "boot failed")
                    return [result]

            # Get VM connection details
            vm_conn = boot_mgr.get_connection_info()

            # Run service checks
            if not tests or 'services' in tests:
                service_results = self._run_service_tests(service_checker, vm_conn, vm_id, artifacts_dir)
                result.test_results.extend(service_results)

            # Run network tests
            if not tests or 'network' in tests:
                network_results = self._run_network_tests(network_tester, vm_conn, vm_id, artifacts_dir)
                result.test_results.extend(network_results)

            # Run package tests
            if not tests or 'packages' in tests:
                package_results = self._run_package_tests(package_tester, vm_conn, vm_id, artifacts_dir)
                result.test_results.extend(package_results)

            # Run benchmarks
            if not tests or 'benchmark' in tests:
                benchmark_results = self._run_benchmarks(boot_mgr, vm_conn, vm_id, artifacts_dir)
                result.test_results.extend(benchmark_results)

        except Exception as e:
            self.logger.error(f"Test run failed with exception: {e}", exc_info=True)
            result.test_results.append(TestResult(
                name="test_runner",
                passed=False,
                duration=0,
                error=str(e)
            ))
        finally:
            result.end_time = time.time()
            self.capture_manager.stop_capture(vm_id)
            self.log_collector.collect_logs(vm_id, artifacts_dir)
            self.results.append(result)

        return [result]

    def _run_parallel(self, arch: str, firmware: str,
                      tests: Optional[List[str]] = None) -> List[VMTestResult]:
        """Run multiple VMs in parallel"""
        max_vms = self.config.test.parallel.max_vms
        futures = []

        with ThreadPoolExecutor(max_workers=max_vms) as executor:
            for i in range(max_vms):
                future = executor.submit(self._run_sequential, arch, firmware, tests)
                futures.append(future)

            results = []
            for future in as_completed(futures):
                try:
                    vm_results = future.result()
                    results.extend(vm_results)
                except Exception as e:
                    self.logger.error(f"Parallel VM failed: {e}", exc_info=True)

        return results

    def _run_boot_test(self, boot_mgr: BootManager, vm_id: str, artifacts_dir: Path) -> TestResult:
        """Run boot test"""
        self.logger.info(f"[{vm_id}] Running boot test...")
        start = time.time()

        try:
            success, details = boot_mgr.boot()
            duration = time.time() - start

            return TestResult(
                name="boot",
                passed=success,
                duration=duration,
                details=details,
                error=None if success else details.get('error', 'Boot failed')
            )
        except Exception as e:
            return TestResult(
                name="boot",
                passed=False,
                duration=time.time() - start,
                error=str(e)
            )

    def _run_service_tests(self, checker: ServiceChecker, vm_conn: Dict,
                           vm_id: str, artifacts_dir: Path) -> List[TestResult]:
        """Run service status verification tests"""
        self.logger.info(f"[{vm_id}] Running service tests...")
        results = []

        for svc in self.config.services.required:
            start = time.time()
            try:
                success, details = checker.check_service(vm_conn, svc)
                results.append(TestResult(
                    name=f"service_{svc['name']}",
                    passed=success,
                    duration=time.time() - start,
                    details=details,
                    error=None if success else details.get('error', 'Service check failed')
                ))
            except Exception as e:
                results.append(TestResult(
                    name=f"service_{svc['name']}",
                    passed=False,
                    duration=time.time() - start,
                    error=str(e)
                ))

        for svc in self.config.services.optional:
            start = time.time()
            try:
                success, details = checker.check_service(vm_conn, svc)
                results.append(TestResult(
                    name=f"service_{svc['name']}",
                    passed=success,
                    duration=time.time() - start,
                    details=details,
                    error=None if success else details.get('error', 'Service check failed')
                ))
            except Exception as e:
                results.append(TestResult(
                    name=f"service_{svc['name']}",
                    passed=False,
                    duration=time.time() - start,
                    error=str(e)
                ))

        return results

    def _run_network_tests(self, tester: NetworkTester, vm_conn: Dict,
                           vm_id: str, artifacts_dir: Path) -> List[TestResult]:
        """Run network connectivity tests"""
        self.logger.info(f"[{vm_id}] Running network tests...")
        results = []

        for test in self.config.network.connectivity:
            start = time.time()
            try:
                success, details = tester.test_connectivity(vm_conn, test)
                results.append(TestResult(
                    name=f"network_{test['type']}_{test['target']}",
                    passed=success,
                    duration=time.time() - start,
                    details=details,
                    error=None if success else details.get('error', 'Network test failed')
                ))
            except Exception as e:
                results.append(TestResult(
                    name=f"network_{test['type']}_{test['target']}",
                    passed=False,
                    duration=time.time() - start,
                    error=str(e)
                ))

        # Test interfaces
        for iface in self.config.network.interfaces:
            start = time.time()
            try:
                success, details = tester.test_interface(vm_conn, iface)
                results.append(TestResult(
                    name=f"network_interface_{iface['name']}",
                    passed=success,
                    duration=time.time() - start,
                    details=details,
                    error=None if success else details.get('error', 'Interface test failed')
                ))
            except Exception as e:
                results.append(TestResult(
                    name=f"network_interface_{iface['name']}",
                    passed=False,
                    duration=time.time() - start,
                    error=str(e)
                ))

        return results

    def _run_package_tests(self, tester: PackageTester, vm_conn: Dict,
                           vm_id: str, artifacts_dir: Path) -> List[TestResult]:
        """Run xbps package operations tests"""
        self.logger.info(f"[{vm_id}] Running package tests...")
        results = []

        for op in self.config.packages.operations:
            start = time.time()
            try:
                success, details = tester.test_operation(vm_conn, op)
                results.append(TestResult(
                    name=f"package_{op}",
                    passed=success,
                    duration=time.time() - start,
                    details=details,
                    error=None if success else details.get('error', 'Package test failed')
                ))
            except Exception as e:
                results.append(TestResult(
                    name=f"package_{op}",
                    passed=False,
                    duration=time.time() - start,
                    error=str(e)
                ))

        return results

    def _run_benchmarks(self, boot_mgr: BootManager, vm_conn: Dict,
                        vm_id: str, artifacts_dir: Path) -> List[TestResult]:
        """Run performance benchmarks"""
        self.logger.info(f"[{vm_id}] Running benchmarks...")
        results = []

        for metric in self.config.benchmark.metrics:
            start = time.time()
            try:
                success, details = self.benchmark_runner.run_benchmark(
                    vm_conn, metric, boot_mgr
                )
                results.append(TestResult(
                    name=f"benchmark_{metric}",
                    passed=success,
                    duration=time.time() - start,
                    details=details,
                    error=None if success else details.get('error', 'Benchmark failed')
                ))
            except Exception as e:
                results.append(TestResult(
                    name=f"benchmark_{metric}",
                    passed=False,
                    duration=time.time() - start,
                    error=str(e)
                ))

        return results

    def _handle_failure(self, vm_id: str, artifacts_dir: Path, reason: str):
        """Handle test failure - capture artifacts"""
        self.logger.error(f"[{vm_id}] Test failed: {reason}")
        self.capture_manager.capture_failure_artifacts(vm_id, artifacts_dir, reason)
        self.log_collector.collect_logs(vm_id, artifacts_dir)

    def generate_report(self, output_path: Optional[str] = None) -> Dict:
        """Generate test report"""
        report = {
            'timestamp': datetime.now().isoformat(),
            'config': asdict(self.config),
            'summary': {
                'total_vms': len(self.results),
                'passed_vms': sum(1 for r in self.results if r.passed),
                'failed_vms': sum(1 for r in self.results if not r.passed),
                'total_tests': sum(len(r.test_results) for r in self.results),
                'passed_tests': sum(sum(1 for t in r.test_results if t.passed) for r in self.results),
                'failed_tests': sum(sum(1 for t in r.test_results if not t.passed) for r in self.results),
            },
            'vms': []
        }

        for vm in self.results:
            vm_report = {
                'vm_id': vm.vm_id,
                'arch': vm.arch,
                'firmware': vm.firmware,
                'duration': vm.duration,
                'passed': vm.passed,
                'artifacts_dir': vm.artifacts_dir,
                'tests': []
            }
            for test in vm.test_results:
                vm_report['tests'].append({
                    'name': test.name,
                    'passed': test.passed,
                    'duration': test.duration,
                    'details': test.details,
                    'error': test.error,
                    'artifacts': test.artifacts
                })
            report['vms'].append(vm_report)

        # Check regression
        if self.config.test.regression.enabled:
            report['regression'] = self._check_regression(report)

        if output_path:
            Path(output_path).parent.mkdir(parents=True, exist_ok=True)
            with open(output_path, 'w') as f:
                json.dump(report, f, indent=2)
            self.logger.info(f"Report saved to {output_path}")

        return report

    def _check_regression(self, report: Dict) -> Dict:
        """Check for performance regressions"""
        baseline_path = Path(self.config.test.regression.baseline_file)
        if not baseline_path.exists():
            return {'status': 'no_baseline', 'message': 'No baseline file found'}

        with open(baseline_path, 'r') as f:
            baseline = json.load(f)

        regression_results = {
            'status': 'checked',
            'alerts': []
        }

        thresholds = self.config.test.regression.thresholds

        for vm in report['vms']:
            for test in vm['tests']:
                if test['name'].startswith('benchmark_'):
                    metric = test['name'].replace('benchmark_', '')
                    baseline_key = f"{vm['arch']}_{vm['firmware']}_{metric}"

                    if baseline_key in baseline.get('benchmarks', {}):
                        baseline_value = baseline['benchmarks'][baseline_key]
                        current_value = test['details'].get('value', 0)

                        if baseline_value > 0:
                            pct_change = ((current_value - baseline_value) / baseline_value) * 100
                            threshold_key = f"{metric}_pct"
                            threshold = thresholds.get(threshold_key, 10)

                            if pct_change > threshold:
                                regression_results['alerts'].append({
                                    'vm': vm['vm_id'],
                                    'metric': metric,
                                    'baseline': baseline_value,
                                    'current': current_value,
                                    'change_pct': pct_change,
                                    'threshold': threshold
                                })

        if regression_results['alerts']:
            regression_results['status'] = 'regression_detected'

        return regression_results

    def update_baseline(self):
        """Update baseline with current results"""
        report = self.generate_report()
        baseline = {
            'timestamp': datetime.now().isoformat(),
            'benchmarks': {}
        }

        for vm in report['vms']:
            for test in vm['tests']:
                if test['name'].startswith('benchmark_'):
                    metric = test['name'].replace('benchmark_', '')
                    key = f"{vm['arch']}_{vm['firmware']}_{metric}"
                    baseline['benchmarks'][key] = test['details'].get('value', 0)

        baseline_path = Path(self.config.test.regression.baseline_file)
        baseline_path.parent.mkdir(parents=True, exist_ok=True)
        with open(baseline_path, 'w') as f:
            json.dump(baseline, f, indent=2)

        self.logger.info(f"Baseline updated at {baseline_path}")


def main():
    parser = argparse.ArgumentParser(description='QEMU Test Automation for RustOS')
    parser.add_argument('--config', default='H:\\rustos\\tests\\qemu\\config\\qemu-config.yaml',
                        help='Path to config file')
    parser.add_argument('--arch', default='x86_64', choices=['x86_64', 'i386', 'aarch64'],
                        help='Target architecture')
    parser.add_argument('--firmware', default='bios', choices=['bios', 'uefi'],
                        help='Firmware type')
    parser.add_argument('--tests', nargs='+',
                        choices=['boot', 'services', 'network', 'packages', 'benchmark'],
                        help='Tests to run (default: all)')
    parser.add_argument('--parallel', action='store_true',
                        help='Run multiple VMs in parallel')
    parser.add_argument('--report', default='H:\\rustos\\tests\\qemu\\artifacts\\report.json',
                        help='Output report path')
    parser.add_argument('--update-baseline', action='store_true',
                        help='Update performance baseline')
    parser.add_argument('--verbose', '-v', action='store_true',
                        help='Verbose output')

    args = parser.parse_args()

    runner = QEMUTestRunner(args.config)

    if args.verbose:
        logging.getLogger().setLevel(logging.DEBUG)

    results = runner.run_tests(
        arch=args.arch,
        firmware=args.firmware,
        tests=args.tests,
        parallel=args.parallel
    )

    report = runner.generate_report(args.report)

    # Print summary
    print("\n" + "="*60)
    print("TEST SUMMARY")
    print("="*60)
    print(f"Total VMs: {report['summary']['total_vms']}")
    print(f"Passed VMs: {report['summary']['passed_vms']}")
    print(f"Failed VMs: {report['summary']['failed_vms']}")
    print(f"Total Tests: {report['summary']['total_tests']}")
    print(f"Passed Tests: {report['summary']['passed_tests']}")
    print(f"Failed Tests: {report['summary']['failed_tests']}")

    for vm in report['vms']:
        status = "PASS" if vm['passed'] else "FAIL"
        print(f"\n  {vm['vm_id']} [{vm['arch']}/{vm['firmware']}] - {status} ({vm['duration']:.1f}s)")
        for test in vm['tests']:
            test_status = "PASS" if test['passed'] else "FAIL"
            print(f"    {test['name']}: {test_status} ({test['duration']:.1f}s)")
            if test['error']:
                print(f"      Error: {test['error']}")

    if 'regression' in report and report['regression']['alerts']:
        print("\n" + "!"*60)
        print("REGRESSION ALERTS")
        print("!"*60)
        for alert in report['regression']['alerts']:
            print(f"  {alert['vm']} - {alert['metric']}: {alert['change_pct']:.1f}% "
                  f"(threshold: {alert['threshold']}%)")

    if args.update_baseline:
        runner.update_baseline()

    # Exit code
    sys.exit(0 if report['summary']['failed_tests'] == 0 else 1)


if __name__ == '__main__':
    main()