#!/usr/bin/env python3
# parallel_runner.py - Run multiple QEMU VMs concurrently
# Usage: python3 parallel_runner.py --iso <iso_path> --tests <test1,test2,...> [options]

import argparse
import subprocess
import sys
import os
import json
import time
import signal
import threading
import queue
from pathlib import Path
from datetime import datetime
from typing import List, Dict, Optional, Any
from dataclasses import dataclass, asdict
from concurrent.futures import ThreadPoolExecutor, as_completed
import logging

# Configure logging
logging.basicConfig(
    level=logging.INFO,
    format='%(asctime)s - %(levelname)s - %(message)s'
)
logger = logging.getLogger(__name__)


@dataclass
class TestResult:
    test_name: str
    status: str  # PASSED, FAILED, SKIPPED, ERROR, TIMEOUT
    duration: float
    output: str
    error: str
    artifacts: List[str]
    vnc_port: int
    ssh_port: int


@dataclass
class TestConfig:
    name: str
    script: str
    description: str
    timeout: int
    requires_network: bool
    requires_storage: bool


# Built-in test configurations
BUILTIN_TESTS = {
    "boot": TestConfig(
        name="boot_test",
        script="boot_test.sh",
        description="Boot ISO and wait for login prompt (BIOS)",
        timeout=120,
        requires_network=False,
        requires_storage=False,
    ),
    "uefi-boot": TestConfig(
        name="uefi_boot_test",
        script="uefi_boot_test.sh",
        description="Boot ISO with OVMF UEFI firmware and wait for login prompt",
        timeout=180,
        requires_network=False,
        requires_storage=False,
    ),
    "login": TestConfig(
        name="login_test",
        script="login_test.sh",
        description="Auto-login as root and run commands",
        timeout=180,
        requires_network=True,
        requires_storage=False,
    ),
    "service": TestConfig(
        name="service_test",
        script="service_test.sh",
        description="Check runit services",
        timeout=180,
        requires_network=True,
        requires_storage=False,
    ),
    "network": TestConfig(
        name="network_test",
        script="network_test.sh",
        description="Network connectivity tests (ping, DNS, HTTP)",
        timeout=180,
        requires_network=True,
        requires_storage=False,
    ),
    "package": TestConfig(
        name="package_test",
        script="package_test.sh",
        description="XBPS package management tests",
        timeout=300,
        requires_network=True,
        requires_storage=True,
    ),
    "logs": TestConfig(
        name="log_collector",
        script="log_collector.sh",
        description="Collect system logs",
        timeout=180,
        requires_network=True,
        requires_storage=False,
    ),
}


class QEMUInstance:
    def __init__(self, instance_id: int, base_vnc: int = 5900, base_ssh: int = 2222):
        self.instance_id = instance_id
        self.vnc_port = base_vnc + instance_id
        self.ssh_port = base_ssh + instance_id
        self.pid: Optional[int] = None
        self.process: Optional[subprocess.Popen] = None
        self.test_dir: Optional[Path] = None
        
    def get_env(self) -> Dict[str, str]:
        env = os.environ.copy()
        env.update({
            "VNC_PORT": str(self.vnc_port),
            "SSH_PORT": str(self.ssh_port),
            "QEMU_INSTANCE_ID": str(self.instance_id),
        })
        return env


class ParallelTestRunner:
    def __init__(
        self,
        iso_path: str,
        test_dir: Path,
        max_parallel: int = 2,
        base_vnc: int = 5900,
        base_ssh: int = 2222,
        qemu_bin: str = "qemu-system-x86_64",
        artifact_dir: Optional[Path] = None,
    ):
        self.iso_path = Path(iso_path).resolve()
        self.test_dir = test_dir.resolve()
        self.max_parallel = max_parallel
        self.base_vnc = base_vnc
        self.base_ssh = base_ssh
        self.qemu_bin = qemu_bin
        self.artifact_dir = artifact_dir or Path.cwd() / "test_artifacts"
        self.artifact_dir.mkdir(parents=True, exist_ok=True)
        
        self.results: List[TestResult] = []
        self.lock = threading.Lock()
        self.running_instances: Dict[int, QEMUInstance] = {}
        self.shutdown_requested = False
        
        # Signal handlers
        signal.signal(signal.SIGINT, self._signal_handler)
        signal.signal(signal.SIGTERM, self._signal_handler)
    
    def _signal_handler(self, signum, frame):
        logger.warning(f"Received signal {signum}, shutting down...")
        self.shutdown_requested = True
        self._cleanup_all()
        sys.exit(130)
    
    def _cleanup_all(self):
        for instance in self.running_instances.values():
            if instance.process and instance.process.poll() is None:
                try:
                    instance.process.terminate()
                    instance.process.wait(timeout=5)
                except:
                    try:
                        instance.process.kill()
                    except:
                        pass
    
    def _find_test_script(self, script_name: str) -> Optional[Path]:
        """Find test script in test directory."""
        script_path = self.test_dir / script_name
        if script_path.exists():
            return script_path
        
        # Also check in current directory
        script_path = Path.cwd() / script_name
        if script_path.exists():
            return script_path
            
        return None
    
    def _run_single_test(
        self,
        test_config: TestConfig,
        instance: QEMUInstance,
        extra_args: List[str] = None,
    ) -> TestResult:
        """Run a single test in a QEMU instance."""
        start_time = time.time()
        script_path = self._find_test_script(test_config.script)
        
        if not script_path:
            return TestResult(
                test_name=test_config.name,
                status="ERROR",
                duration=time.time() - start_time,
                output="",
                error=f"Test script not found: {test_config.script}",
                artifacts=[],
                vnc_port=instance.vnc_port,
                ssh_port=instance.ssh_port,
            )
        
        # Prepare test directory
        instance.test_dir = self.artifact_dir / f"{test_config.name}_{instance.instance_id}_{datetime.now().strftime('%Y%m%d_%H%M%S')}"
        instance.test_dir.mkdir(parents=True, exist_ok=True)
        
        # Build command
        cmd = [
            "bash", str(script_path),
            str(self.iso_path),
            str(test_config.timeout),
        ]
        if extra_args:
            cmd.extend(extra_args)
        
        logger.info(f"[Instance {instance.instance_id}] Starting {test_config.name} on VNC:{instance.vnc_port} SSH:{instance.ssh_port}")
        logger.debug(f"[Instance {instance.instance_id}] Command: {' '.join(cmd)}")
        
        # Run test
        env = instance.get_env()
        env["ARTIFACT_DIR"] = str(instance.test_dir)
        
        try:
            instance.process = subprocess.Popen(
                cmd,
                cwd=str(self.test_dir),
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                bufsize=1,
            )
            
            # Capture output with timeout
            output_lines = []
            try:
                for line in instance.process.stdout:
                    output_lines.append(line)
                    logger.debug(f"[{test_config.name}] {line.rstrip()}")
                
                instance.process.wait(timeout=test_config.timeout + 30)
                returncode = instance.process.returncode
                
            except subprocess.TimeoutExpired:
                instance.process.kill()
                instance.process.wait()
                return TestResult(
                    test_name=test_config.name,
                    status="TIMEOUT",
                    duration=time.time() - start_time,
                    output="".join(output_lines),
                    error=f"Test timed out after {test_config.timeout}s",
                    artifacts=[],
                    vnc_port=instance.vnc_port,
                    ssh_port=instance.ssh_port,
                )
            
            output = "".join(output_lines)
            duration = time.time() - start_time
            
            # Collect artifacts
            artifacts = []
            if instance.test_dir.exists():
                artifacts = [str(f) for f in instance.test_dir.rglob("*") if f.is_file()]
            
            status = "PASSED" if returncode == 0 else "FAILED"
            
            logger.info(f"[Instance {instance.instance_id}] {test_config.name} {status} in {duration:.1f}s")
            
            return TestResult(
                test_name=test_config.name,
                status=status,
                duration=duration,
                output=output,
                error="" if returncode == 0 else f"Exit code: {returncode}",
                artifacts=artifacts,
                vnc_port=instance.vnc_port,
                ssh_port=instance.ssh_port,
            )
            
        except Exception as e:
            logger.error(f"[Instance {instance.instance_id}] Error running {test_config.name}: {e}")
            return TestResult(
                test_name=test_config.name,
                status="ERROR",
                duration=time.time() - start_time,
                output="",
                error=str(e),
                artifacts=[],
                vnc_port=instance.vnc_port,
                ssh_port=instance.ssh_port,
            )
        finally:
            instance.process = None
    
    def run_tests(
        self,
        test_names: List[str],
        extra_args: Dict[str, List[str]] = None,
    ) -> List[TestResult]:
        """Run multiple tests in parallel."""
        extra_args = extra_args or {}
        
        # Validate tests
        test_configs = []
        for name in test_names:
            if name in BUILTIN_TESTS:
                test_configs.append(BUILTIN_TESTS[name])
            else:
                logger.warning(f"Unknown test: {name}, skipping")
        
        if not test_configs:
            logger.error("No valid tests to run")
            return []
        
        logger.info(f"Running {len(test_configs)} tests with max {self.max_parallel} parallel")
        logger.info(f"ISO: {self.iso_path}")
        logger.info(f"Artifact directory: {self.artifact_dir}")
        
        # Run tests with thread pool
        with ThreadPoolExecutor(max_workers=self.max_parallel) as executor:
            futures = {}
            
            for i, test_config in enumerate(test_configs):
                if self.shutdown_requested:
                    break
                    
                instance = QEMUInstance(i, self.base_vnc, self.base_ssh)
                self.running_instances[i] = instance
                
                future = executor.submit(
                    self._run_single_test,
                    test_config,
                    instance,
                    extra_args.get(test_config.name, []),
                )
                futures[future] = (test_config, instance)
            
            # Collect results
            for future in as_completed(futures):
                if self.shutdown_requested:
                    break
                    
                test_config, instance = futures[future]
                try:
                    result = future.result()
                    with self.lock:
                        self.results.append(result)
                except Exception as e:
                    logger.error(f"Test {test_config.name} raised exception: {e}")
                    with self.lock:
                        self.results.append(TestResult(
                            test_name=test_config.name,
                            status="ERROR",
                            duration=0,
                            output="",
                            error=str(e),
                            artifacts=[],
                            vnc_port=instance.vnc_port,
                            ssh_port=instance.ssh_port,
                        ))
                
                # Cleanup instance
                del self.running_instances[instance.instance_id]
        
        return self.results
    
    def print_summary(self):
        """Print test results summary."""
        print("\n" + "=" * 60)
        print("TEST RESULTS SUMMARY")
        print("=" * 60)
        
        passed = sum(1 for r in self.results if r.status == "PASSED")
        failed = sum(1 for r in self.results if r.status == "FAILED")
        errors = sum(1 for r in self.results if r.status == "ERROR")
        timeouts = sum(1 for r in self.results if r.status == "TIMEOUT")
        total = len(self.results)
        
        for result in self.results:
            status_symbol = {
                "PASSED": "✓",
                "FAILED": "✗",
                "ERROR": "⚠",
                "TIMEOUT": "⏱",
                "SKIPPED": "○",
            }.get(result.status, "?")
            
            print(f"  {status_symbol} {result.test_name:20s} {result.status:8s} ({result.duration:.1f}s) VNC:{result.vnc_port} SSH:{result.ssh_port}")
        
        print("-" * 60)
        print(f"  Total: {total}  Passed: {passed}  Failed: {failed}  Errors: {errors}  Timeouts: {timeouts}")
        print("=" * 60)
    
    def save_results_json(self, output_path: Path):
        """Save results to JSON file."""
        data = {
            "timestamp": datetime.now().isoformat(),
            "iso_path": str(self.iso_path),
            "max_parallel": self.max_parallel,
            "results": [asdict(r) for r in self.results],
        }
        with open(output_path, "w") as f:
            json.dump(data, f, indent=2)
        logger.info(f"Results saved to {output_path}")
    
    def save_results_junit(self, output_path: Path):
        """Save results in JUnit XML format."""
        import xml.etree.ElementTree as ET
        
        testsuites = ET.Element("testsuites")
        testsuite = ET.SubElement(testsuites, "testsuite", {
            "name": "rustos-qemu-tests",
            "tests": str(len(self.results)),
            "failures": str(sum(1 for r in self.results if r.status in ("FAILED", "ERROR", "TIMEOUT"))),
            "time": str(sum(r.duration for r in self.results)),
            "timestamp": datetime.now().isoformat(),
        })
        
        for result in self.results:
            testcase = ET.SubElement(testsuite, "testcase", {
                "name": result.test_name,
                "classname": "qemu.test",
                "time": f"{result.duration:.3f}",
            })
            
            if result.status != "PASSED":
                failure = ET.SubElement(testcase, "failure", {
                    "message": result.error or f"Test {result.status}",
                    "type": result.status,
                })
                failure.text = result.output[-5000:] if result.output else ""
            
            system_out = ET.SubElement(testcase, "system-out")
            system_out.text = result.output[-10000:] if result.output else ""
            
            # Add artifacts as properties
            for artifact in result.artifacts:
                prop = ET.SubElement(testcase, "property", {
                    "name": "artifact",
                    "value": artifact,
                })
        
        tree = ET.ElementTree(testsuites)
        tree.write(output_path, encoding="utf-8", xml_declaration=True)
        logger.info(f"JUnit results saved to {output_path}")


def main():
    parser = argparse.ArgumentParser(
        description="Run multiple QEMU tests in parallel",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=f"""
Available tests:
{chr(10).join(f'  {name:12s} - {cfg.description}' for name, cfg in BUILTIN_TESTS.items())}

Examples:
  python3 parallel_runner.py --iso rustos.iso --tests boot,login,service
  python3 parallel_runner.py --iso rustos.iso --tests all --max-parallel 4
  python3 parallel_runner.py --iso rustos.iso --tests network,package --artifacts ./results
        """
    )
    
    parser.add_argument("--iso", required=True, help="Path to ISO image")
    parser.add_argument("--tests", default="all", 
                        help="Comma-separated test names or 'all' (default: all)")
    parser.add_argument("--test-dir", default=".", help="Directory containing test scripts")
    parser.add_argument("--max-parallel", type=int, default=2, 
                        help="Maximum parallel VMs (default: 2)")
    parser.add_argument("--base-vnc", type=int, default=5900, 
                        help="Base VNC port (default: 5900)")
    parser.add_argument("--base-ssh", type=int, default=2222, 
                        help="Base SSH port (default: 2222)")
    parser.add_argument("--qemu-bin", default="qemu-system-x86_64", 
                        help="QEMU binary (default: qemu-system-x86_64)")
    parser.add_argument("--artifacts", help="Artifact output directory")
    parser.add_argument("--output-json", help="Save results as JSON")
    parser.add_argument("--output-junit", help="Save results as JUnit XML")
    parser.add_argument("--verbose", "-v", action="store_true", help="Verbose output")
    
    args = parser.parse_args()
    
    if args.verbose:
        logging.getLogger().setLevel(logging.DEBUG)
    
    # Parse test list
    if args.tests.lower() == "all":
        test_names = list(BUILTIN_TESTS.keys())
    else:
        test_names = [t.strip() for t in args.tests.split(",")]
    
    # Validate ISO
    iso_path = Path(args.iso)
    if not iso_path.exists():
        logger.error(f"ISO not found: {iso_path}")
        sys.exit(1)
    
    # Create runner
    runner = ParallelTestRunner(
        iso_path=str(iso_path),
        test_dir=Path(args.test_dir),
        max_parallel=args.max_parallel,
        base_vnc=args.base_vnc,
        base_ssh=args.base_ssh,
        qemu_bin=args.qemu_bin,
        artifact_dir=Path(args.artifacts) if args.artifacts else None,
    )
    
    # Run tests
    try:
        runner.run_tests(test_names)
    except KeyboardInterrupt:
        logger.warning("Interrupted by user")
        sys.exit(130)
    except Exception as e:
        logger.error(f"Runner error: {e}")
        sys.exit(1)
    
    # Print summary
    runner.print_summary()
    
    # Save results
    if args.output_json:
        runner.save_results_json(Path(args.output_json))
    
    if args.output_junit:
        runner.save_results_junit(Path(args.output_junit))
    
    # Exit code based on results
    failed = sum(1 for r in runner.results if r.status in ("FAILED", "ERROR", "TIMEOUT"))
    sys.exit(1 if failed > 0 else 0)


if __name__ == "__main__":
    main()