#!/usr/bin/env python3
"""
Complete UEFI boot + service verification test for RustOS ISO.
Run on Linux with KVM.
"""

import asyncio
import argparse
import logging
import os
import sys
import subprocess
import time
import uuid
from pathlib import Path
from typing import Dict, List, Optional, Tuple
from dataclasses import dataclass

logging.basicConfig(
    level=logging.INFO,
    format="%(asctime)s [%(levelname)s] %(message)s"
)
logger = logging.getLogger(__name__)


@dataclass
class TestResult:
    success: bool
    boot_time: float
    details: Dict
    error: Optional[str] = None
    boot_log: Optional[str] = None
    service_log: Optional[str] = None


class RustOSTester:
    def __init__(
        self,
        iso_path: str,
        qemu_bin: str = "qemu-system-x86_64",
        timeout: int = 300,
        artifacts_dir: str = "test_results",
        ovmf_code: Optional[str] = None,
        ovmf_vars: Optional[str] = None,
    ):
        self.iso_path = Path(iso_path)
        self.qemu_bin = qemu_bin
        self.timeout = timeout
        self.artifacts_dir = Path(artifacts_dir)
        self.artifacts_dir.mkdir(parents=True, exist_ok=True)
        
        # OVMF paths
        self.ovmf_code = self._find_ovmf(ovmf_code, "OVMF_CODE", [
            "/usr/share/OVMF/OVMF_CODE.fd",
            "/usr/share/edk2/ovmf/OVMF_CODE.fd",
            "/usr/share/edk2/x64/OVMF_CODE.fd",
            "/usr/share/qemu/OVMF_CODE.fd",
        ])
        self.ovmf_vars = self._find_ovmf(ovmf_vars, "OVMF_VARS", [
            "/usr/share/OVMF/OVMF_VARS.fd",
            "/usr/share/edk2/ovmf/OVMF_VARS.fd",
            "/usr/share/edk2/x64/OVMF_VARS.fd",
            "/usr/share/qemu/OVMF_VARS.fd",
        ])
        
        # Runtime state
        self.test_id = uuid.uuid4().hex[:8]
        self.test_dir = self.artifacts_dir / f"test_{self.test_id}"
        self.test_dir.mkdir(parents=True, exist_ok=True)
        self.serial_log = self.test_dir / "serial.log"
        self.pid_file = self.test_dir / "qemu.pid"
        self.ssh_port = 2222 + (uuid.uuid4().int % 1000)
        self.vnc_port = 5900 + (uuid.uuid4().int % 100)
        self.mac_addr = f"52:54:00:{uuid.uuid4().int % 256:02x}:{uuid.uuid4().int % 256:02x}:{uuid.uuid4().int % 256:02x}"
        self.process: Optional[subprocess.Popen] = None
        self.qemu_pid: Optional[int] = None

    def _find_ovmf(self, override: Optional[str], name: str, paths: List[str]) -> Path:
        if override and Path(override).exists():
            return Path(override)
        env_var = name.replace(".", "_")
        env_path = os.environ.get(env_var)
        if env_path and Path(env_path).exists():
            return Path(env_path)
        for path in paths:
            if Path(path).exists():
                return Path(path)
        raise FileNotFoundError(
            f"{name} not found. Tried: {paths + ([override] if override else []) + ([env_path] if env_path else [])}\n"
            f"Set {env_var} or install edk2-ovmf package"
        )

    def _check_kvm(self) -> bool:
        return os.access("/dev/kvm", os.R_OK | os.W_OK)

    def build_qemu_cmd(self) -> List[str]:
        if not self._check_kvm():
            raise RuntimeError("KVM not available (/dev/kvm not accessible)")
        
        return [
            self.qemu_bin,
            "-accel", "kvm",
            "-m", "2G",
            "-smp", "2",
            "-machine", "q35",
            "-cpu", "host",
            "-bios", str(self.ovmf_code),
            "-drive", f"if=pflash,format=raw,file={self.ovmf_vars}",
            "-cdrom", str(self.iso_path),
            "-boot", "d",
            "-netdev", f"user,id=net0,hostfwd=tcp::{{self.ssh_port}}-:22",
            "-device", f"virtio-net-pci,netdev=net0,mac={self.mac_addr}",
            "-serial", f"file:{self.serial_log}",
            "-display", f"vnc=:{self.vnc_port}",
            "-daemonize",
            "-pidfile", str(self.pid_file),
            "-name", "rustos-test",
        ]

    async def run(self) -> TestResult:
        start_time = time.time()
        
        if not self.iso_path.exists():
            return TestResult(False, 0, {}, f"ISO not found: {self.iso_path}")
        
        logger.info(f"Testing ISO: {self.iso_path}")
        logger.info(f"Timeout: {self.timeout}s")
        logger.info(f"OVMF_CODE: {self.ovmf_code}")
        logger.info(f"OVMF_VARS: {self.ovmf_vars}")
        logger.info(f"Serial log: {self.serial_log}")
        logger.info(f"SSH port: {self.ssh_port}, VNC port: {self.vnc_port}")
        
        # Start QEMU
        cmd = self.build_qemu_cmd()
        logger.info(f"QEMU command: {' '.join(cmd)}")
        
        try:
            self.process = subprocess.Popen(
                cmd,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                bufsize=1,
            )
            
            # Wait for PID file
            for _ in range(10):
                if self.pid_file.exists():
                    self.qemu_pid = int(self.pid_file.read_text().strip())
                    break
                await asyncio.sleep(0.5)
            else:
                self.qemu_pid = self.process.pid
            
            logger.info(f"QEMU started with PID: {self.qemu_pid}")
            
            # Wait for boot
            boot_success, boot_details = await self._wait_for_boot(start_time)
            boot_time = time.time() - start_time
            
            if not boot_success:
                return TestResult(
                    False, boot_time, boot_details,
                    boot_details.get('error', 'Boot failed'),
                    boot_log=str(self.serial_log) if self.serial_log.exists() else None
                )
            
            logger.info(f"Boot successful in {boot_time:.1f}s, verifying services...")
            
            # Verify services
            svc_success, svc_details = await self._verify_services()
            
            # Save logs
            timestamp = time.strftime("%Y%m%d_%H%M%S")
            boot_log_path = self.artifacts_dir / f"boot_{timestamp}.log"
            svc_log_path = self.artifacts_dir / f"services_{timestamp}.log"
            
            if self.serial_log.exists():
                self.serial_log.replace(boot_log_path)
            
            # Write service log
            svc_log_path.write_text(svc_details.get('output', ''))
            
            overall_success = boot_success and svc_success
            return TestResult(
                success=overall_success,
                boot_time=boot_time,
                details={**boot_details, **svc_details},
                error=svc_details.get('error') if not svc_success else None,
                boot_log=str(boot_log_path),
                service_log=str(svc_log_path),
            )
            
        except Exception as e:
            logger.error(f"Test failed: {e}")
            return TestResult(False, time.time() - start_time, {}, str(e))
        finally:
            await self._cleanup()

    async def _wait_for_boot(self, start_time: float) -> Tuple[bool, Dict]:
        boot_patterns = ["UEFI", "EFI", "GRUB", "Loading", "Welcome to", "Starting", "kernel", "initramfs", "runit"]
        login_patterns = ["login:", "rustos login:", "# ", "$ "]
        
        boot_detected = False
        details = {}
        
        while time.time() - start_time < self.timeout:
            # Check process
            if self.process and self.process.poll() is not None:
                return False, {'error': 'QEMU terminated unexpectedly', 'exit_code': self.process.returncode}
            
            if self.serial_log.exists():
                content = self.serial_log.read_text()
                lines = content.splitlines()
                
                if not boot_detected:
                    for line in lines:
                        for pattern in boot_patterns:
                            if pattern.lower() in line.lower():
                                boot_detected = True
                                details['boot_detected_at'] = time.time() - start_time
                                details['boot_line'] = line.strip()
                                logger.info(f"Boot progress: {line.strip()}")
                                break
                        if boot_detected:
                            break
                
                if boot_detected:
                    for line in lines:
                        for pattern in login_patterns:
                            if pattern in line:
                                details['login_detected_at'] = time.time() - start_time
                                details['login_line'] = line.strip()
                                logger.info(f"Login prompt: {line.strip()}")
                                await asyncio.sleep(2)  # Stabilize
                                return True, details
            
            await asyncio.sleep(0.5)
        
        output = self.serial_log.read_text() if self.serial_log.exists() else ""
        if not boot_detected:
            return False, {'error': 'Boot timeout - no boot signs', 'output': output}
        return False, {'error': 'Login timeout - boot completed but no prompt', 'output': output}

    async def _verify_services(self) -> Tuple[bool, Dict]:
        # Wait for SSH
        ssh_ready = False
        for _ in range(60):
            try:
                proc = await asyncio.create_subprocess_exec(
                    "nc", "-z", "localhost", str(self.ssh_port),
                    stdout=asyncio.subprocess.DEVNULL,
                    stderr=asyncio.subprocess.DEVNULL
                )
                await proc.wait()
                if proc.returncode == 0:
                    ssh_ready = True
                    break
            except Exception:
                pass
            await asyncio.sleep(1)
        
        output_lines = []
        
        if not ssh_ready:
            logger.warning("SSH not ready, analyzing serial log")
            await asyncio.sleep(5)
            if self.serial_log.exists():
                content = self.serial_log.read_text()
                for line in content.splitlines():
                    if any(svc in line.lower() for svc in ['runsvdir', 'dhcpcd', 'udevd', 'dbus', 'service', 'starting', 'started', 'run:']):
                        output_lines.append(line)
            return self._analyze_services('\n'.join(output_lines))
        
        logger.info("SSH ready, checking services via SSH...")
        
        ssh_opts = [
            "-o", "StrictHostKeyChecking=no",
            "-o", "UserKnownHostsFile=/dev/null",
            "-o", "ConnectTimeout=10",
            "-o", "BatchMode=yes",
        ]
        
        async def run_ssh(cmd: str) -> str:
            try:
                proc = await asyncio.create_subprocess_exec(
                    "ssh", *ssh_opts, "-p", str(self.ssh_port), "root@localhost", cmd,
                    stdout=asyncio.subprocess.PIPE,
                    stderr=asyncio.subprocess.PIPE,
                )
                stdout, stderr = await asyncio.wait_for(proc.communicate(), timeout=30)
                return stdout.decode('utf-8', errors='replace').strip()
            except Exception as e:
                return f"ERROR: {e}"
        
        # Run service checks
        checks = [
            ("Process list", "ps aux | grep -E '(runsvdir|runit|udevd|dhcpcd|dbus)' | grep -v grep"),
            ("Runit status", "sv status /etc/runit/runsvdir/default/* 2>/dev/null; sv status /var/service/* 2>/dev/null"),
            ("Service dirs", "ls -la /etc/runit/runsvdir/default/ 2>/dev/null; ls -la /var/service/ 2>/dev/null; ls -la /etc/sv/ 2>/dev/null"),
            ("udev", "udevadm --version 2>/dev/null; ps aux | grep -E 'udevd' | grep -v grep; ls -la /run/udev/ 2>/dev/null"),
            ("dhcpcd", "dhcpcd --version 2>/dev/null; ps aux | grep -E 'dhcpcd' | grep -v grep; cat /var/run/dhcpcd*.pid 2>/dev/null"),
            ("dbus", "dbus-daemon --version 2>/dev/null; ps aux | grep -E 'dbus-daemon' | grep -v grep; ls -la /var/run/dbus/ 2>/dev/null"),
            ("Init", "cat /proc/1/comm 2>/dev/null; cat /proc/1/cmdline 2>/dev/null"),
        ]
        
        for name, cmd in checks:
            output_lines.append(f"=== {name} ===")
            result = await run_ssh(cmd)
            output_lines.append(result)
            output_lines.append("")
        
        full_output = '\n'.join(output_lines)
        return self._analyze_services(full_output)

    def _analyze_services(self, output: str) -> Tuple[bool, Dict]:
        required = ["runit", "udevd", "dhcpcd"]
        all_ok = True
        details = {'output': output}
        
        for svc in required:
            if svc.lower() in output.lower():
                # Check for running state
                running = False
                if f"run: {svc}" in output or f"{svc}: run" in output:
                    running = True
                elif svc.lower() in output.lower() and "PID" in output:
                    running = True
                
                if running:
                    logger.info(f"Required service {svc}: RUNNING ✅")
                    details[f'{svc}_status'] = 'running'
                else:
                    logger.warning(f"Required service {svc}: mentioned but unclear")
                    details[f'{svc}_status'] = 'unclear'
                    all_ok = False
            else:
                logger.error(f"Required service {svc}: NOT FOUND ❌")
                details[f'{svc}_status'] = 'missing'
                all_ok = False
        
        if not all_ok:
            details['error'] = "One or more required services not running"
        
        return all_ok, details

    async def _cleanup(self):
        if self.process:
            try:
                self.process.terminate()
                await asyncio.wait_for(asyncio.get_event_loop().run_in_executor(None, self.process.wait), timeout=10)
            except Exception:
                try:
                    self.process.kill()
                    await asyncio.wait_for(asyncio.get_event_loop().run_in_executor(None, self.process.wait), timeout=5)
                except Exception:
                    pass


async def main():
    parser = argparse.ArgumentParser(description="Test RustOS ISO with UEFI boot and service verification")
    parser.add_argument("iso_path", help="Path to ISO file")
    parser.add_argument("--timeout", type=int, default=300, help="Boot timeout in seconds")
    parser.add_argument("--qemu", default="qemu-system-x86_64", help="QEMU binary path")
    parser.add_argument("--artifacts", default="test_results", help="Artifacts directory")
    parser.add_argument("--ovmf-code", help="OVMF_CODE.fd path override")
    parser.add_argument("--ovmf-vars", help="OVMF_VARS.fd path override")
    parser.add_argument("-v", "--verbose", action="store_true", help="Verbose output")
    
    args = parser.parse_args()
    
    if args.verbose:
        logging.getLogger().setLevel(logging.DEBUG)
    
    # Check prerequisites
    if not os.access("/dev/kvm", os.R_OK | os.W_OK):
        print("ERROR: KVM not available. Add user to kvm group: sudo usermod -aG kvm $USER")
        sys.exit(1)
    
    tester = RustOSTester(
        iso_path=args.iso_path,
        qemu_bin=args.qemu,
        timeout=args.timeout,
        artifacts_dir=args.artifacts,
        ovmf_code=args.ovmf_code,
        ovmf_vars=args.ovmf_vars,
    )
    
    result = await tester.run()
    
    print("\n" + "="*50)
    if result.success:
        print(f"✅ ALL TESTS PASSED")
        print(f"   Boot time: {result.boot_time:.1f}s")
        print(f"   Services: runit, udevd, dhcpcd running")
    else:
        print(f"❌ TEST FAILED: {result.error}")
    print("="*50)
    
    if result.boot_log:
        print(f"Boot log: {result.boot_log}")
    if result.service_log:
        print(f"Service log: {result.service_log}")
    
    sys.exit(0 if result.success else 1)


if __name__ == "__main__":
    asyncio.run(main())