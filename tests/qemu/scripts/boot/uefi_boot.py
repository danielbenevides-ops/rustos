#!/usr/bin/env python3
"""
UEFI Boot Test for RustOS ISO
Boots ISO with OVMF UEFI firmware and verifies boot to prompt.
Runs without admin/root privileges using WHPX/TCG acceleration.
"""

import asyncio
import logging
import os
import subprocess
import sys
import time
import uuid
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Optional, Tuple

logger = logging.getLogger(__name__)


@dataclass
class UefiBootResult:
    """Result of UEFI boot operation"""
    success: bool
    boot_time: float
    details: Dict
    error: Optional[str] = None
    serial_log: Optional[str] = None


class UefiBootTester:
    """Tests UEFI boot of RustOS ISO with OVMF firmware"""
    
    # Common OVMF firmware paths
    OVMF_CODE_PATHS = [
        Path("/usr/share/OVMF/OVMF_CODE.fd"),
        Path("/usr/share/edk2/ovmf/OVMF_CODE.fd"),
        Path("/usr/share/edk2/x64/OVMF_CODE.fd"),
        Path("/usr/share/qemu/OVMF_CODE.fd"),
        Path("C:/Program Files/qemu/share/qemu/OVMF_CODE.fd"),
        Path("/mnt/c/Program Files/qemu/share/qemu/OVMF_CODE.fd"),
    ]
    
    OVMF_VARS_PATHS = [
        Path("/usr/share/OVMF/OVMF_VARS.fd"),
        Path("/usr/share/edk2/ovmf/OVMF_VARS.fd"),
        Path("/usr/share/edk2/x64/OVMF_VARS.fd"),
        Path("/usr/share/qemu/OVMF_VARS.fd"),
        Path("C:/Program Files/qemu/share/qemu/OVMF_VARS.fd"),
        Path("/mnt/c/Program Files/qemu/share/qemu/OVMF_VARS.fd"),
    ]
    
    def __init__(
        self,
        iso_path: str,
        qemu_bin: str = "qemu-system-x86_64",
        timeout: int = 180,
        artifacts_dir: Optional[Path] = None,
        ovmf_code: Optional[str] = None,
        ovmf_vars: Optional[str] = None,
    ):
        self.iso_path = Path(iso_path)
        self.qemu_bin = qemu_bin
        self.timeout = timeout
        self.artifacts_dir = artifacts_dir or Path("artifacts")
        self.artifacts_dir.mkdir(parents=True, exist_ok=True)
        
        # Override OVMF paths if provided via env or args
        self.ovmf_code = self._find_ovmf(ovmf_code, self.OVMF_CODE_PATHS, "OVMF_CODE")
        self.ovmf_vars = self._find_ovmf(ovmf_vars, self.OVMF_VARS_PATHS, "OVMF_VARS")
        
        # Test runtime state
        self.test_dir = self.artifacts_dir / f"uefi_boot_{uuid.uuid4().hex[:8]}"
        self.test_dir.mkdir(parents=True, exist_ok=True)
        self.serial_log = self.test_dir / "serial.log"
        self.boot_log = self.test_dir / "boot.log"
        self.pid_file = self.test_dir / "qemu.pid"
        self.process: Optional[subprocess.Popen] = None
        self.ssh_port = 2222 + (uuid.uuid4().int % 1000)
        self.vnc_port = 5900 + (uuid.uuid4().int % 100)
        self.mac_addr = f"52:54:00:{uuid.uuid4().int % 256:02x}:{uuid.uuid4().int % 256:02x}:{uuid.uuid4().int % 256:02x}"
        self.kvm_flag = ""
        
    def _find_ovmf(self, override: Optional[str], paths: List[Path], name: str) -> Path:
        """Find OVMF firmware file"""
        if override and Path(override).exists():
            logger.info(f"Using {name} from override: {override}")
            return Path(override)
        
        # Check environment variable
        env_var = name.replace(".", "_")
        env_path = os.environ.get(env_var)
        if env_path and Path(env_path).exists():
            logger.info(f"Using {name} from env: {env_path}")
            return Path(env_path)
        
        # Check common paths
        for path in paths:
            if path.exists():
                logger.info(f"Found {name} at: {path}")
                return path
        
        # List attempted paths for error message
        attempted = [str(p) for p in paths]
        if override:
            attempted.insert(0, override)
        if env_path:
            attempted.insert(0, env_path)
        
        raise FileNotFoundError(
            f"{name} not found. Tried paths:\n  " + "\n  ".join(attempted) +
            f"\nSet {env_var} environment variable or install edk2-ovmf package"
        )
    
    def _detect_accelerator(self) -> str:
        """Detect available accelerator (no root/admin required)"""
        if sys.platform in ("win32", "cygwin", "msys"):
            # Windows - check for WHPX, HAXM, fallback to TCG
            try:
                result = subprocess.run(
                    [self.qemu_bin, "-accel", "help"],
                    capture_output=True, text=True, timeout=5
                )
                if "whpx" in result.stdout:
                    return "-accel whpx"
                elif "haxm" in result.stdout:
                    return "-accel haxm"
            except Exception:
                pass
            return "-accel tcg,thread=multi"
        else:
            # Linux/macOS - check KVM
            if os.access("/dev/kvm", os.R_OK | os.W_OK):
                return "-accel kvm"
            return "-accel tcg,thread=multi"
    
    def build_qemu_cmd(self) -> List[str]:
        """Build QEMU command line for UEFI boot"""
        self.kvm_flag = self._detect_accelerator()
        logger.info(f"Using accelerator: {self.kvm_flag}")
        
        cmd = [
            self.qemu_bin,
            *self.kvm_flag.split(),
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
            "-name", "rustos-uefi-boot-test",
        ]
        return cmd
    
    async def run(self) -> UefiBootResult:
        """Run the UEFI boot test"""
        start_time = time.time()
        
        # Validate ISO
        if not self.iso_path.exists():
            return UefiBootResult(
                success=False,
                boot_time=0,
                details={},
                error=f"ISO not found: {self.iso_path}"
            )
        
        logger.info(f"Starting UEFI boot test for: {self.iso_path}")
        logger.info(f"Timeout: {self.timeout}s")
        logger.info(f"OVMF_CODE: {self.ovmf_code}")
        logger.info(f"OVMF_VARS: {self.ovmf_vars}")
        logger.info(f"Serial log: {self.serial_log}")
        logger.info(f"SSH port: {self.ssh_port}, VNC port: {self.vnc_port}")
        
        # Build and run QEMU
        cmd = self.build_qemu_cmd()
        logger.info(f"QEMU command: {' '.join(cmd)}")
        
        try:
            # Start QEMU
            self.process = subprocess.Popen(
                cmd,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                bufsize=1,
                creationflags=subprocess.CREATE_NEW_PROCESS_GROUP if os.name == 'nt' else 0
            )
            
            # Get PID
            time.sleep(1)
            pid = None
            if self.pid_file.exists():
                pid = self.pid_file.read_text().strip()
            elif self.process.pid:
                pid = str(self.process.pid)
            
            logger.info(f"QEMU started with PID: {pid}")
            
            # Wait for boot and login prompt
            success, details = await self._wait_for_boot(start_time)
            
            boot_time = time.time() - start_time
            details['boot_time'] = boot_time
            details['ssh_port'] = self.ssh_port
            details['vnc_port'] = self.vnc_port
            details['pid'] = pid
            
            # Copy serial log to boot log
            if self.serial_log.exists():
                self.boot_log.write_text(self.serial_log.read_text())
            
            # Copy logs to artifacts directory
            timestamp = time.strftime("%Y%m%d_%H%M%S")
            if success:
                self.serial_log.replace(self.artifacts_dir / f"uefi_boot_serial_{timestamp}.log")
                self.boot_log.replace(self.artifacts_dir / f"uefi_boot_{timestamp}.log")
            else:
                self.serial_log.replace(self.artifacts_dir / f"uefi_boot_serial_FAILED_{timestamp}.log")
                self.boot_log.replace(self.artifacts_dir / f"uefi_boot_FAILED_{timestamp}.log")
            
            return UefiBootResult(
                success=success,
                boot_time=boot_time,
                details=details,
                error=details.get('error') if not success else None,
                serial_log=str(self.artifacts_dir / f"uefi_boot_serial_{timestamp}.log")
            )
            
        except Exception as e:
            logger.error(f"Boot test failed: {e}")
            return UefiBootResult(
                success=False,
                boot_time=time.time() - start_time,
                details={'error': str(e)},
                error=str(e)
            )
        finally:
            await self._cleanup()
    
    async def _wait_for_boot(self, start_time: float) -> Tuple[bool, Dict]:
        """Wait for VM to boot and reach login prompt"""
        boot_patterns = [
            "UEFI", "EFI", "GRUB", "Loading", "Welcome to",
            "Starting", "kernel", "initramfs", "systemd", "runit",
        ]
        
        login_patterns = [
            "login:", "Welcome to", "rustos login:", "# ", "$ "
        ]
        
        boot_detected = False
        login_detected = False
        boot_output = []
        details = {}
        
        try:
            while time.time() - start_time < self.timeout:
                # Check if process died
                if self.process and self.process.poll() is not None:
                    output = self.process.stdout.read() if self.process.stdout else ""
                    boot_output.append(output)
                    return False, {
                        'error': 'QEMU process terminated unexpectedly',
                        'output': ''.join(boot_output),
                        'exit_code': self.process.returncode
                    }
                
                # Read serial log
                if self.serial_log.exists():
                    content = self.serial_log.read_text()
                    lines = content.splitlines()
                    
                    # Check for new boot progress
                    if not boot_detected:
                        for line in lines:
                            for pattern in boot_patterns:
                                if pattern.lower() in line.lower():
                                    boot_detected = True
                                    details['boot_detected_at'] = time.time() - start_time
                                    details['boot_line'] = line.strip()
                                    logger.info(f"Boot progress detected: {line.strip()}")
                                    break
                            if boot_detected:
                                break
                    
                    # Check for login prompt
                    if boot_detected and not login_detected:
                        for line in lines:
                            for pattern in login_patterns:
                                if pattern in line:
                                    login_detected = True
                                    details['login_detected_at'] = time.time() - start_time
                                    details['login_line'] = line.strip()
                                    logger.info(f"Login prompt detected: {line.strip()}")
                                    break
                            if login_detected:
                                break
                    
                    if login_detected:
                        # Wait a bit for stable prompt
                        await asyncio.sleep(2)
                        return True, details
                
                await asyncio.sleep(0.5)
            
            # Timeout
            output = self.serial_log.read_text() if self.serial_log.exists() else ""
            if not boot_detected:
                return False, {'error': 'Boot timeout - no boot signs detected', 'output': output}
            elif not login_detected:
                return False, {'error': 'Login timeout - boot completed but no login prompt', 'output': output}
                
        except Exception as e:
            output = self.serial_log.read_text() if self.serial_log.exists() else ""
            return False, {'error': f'Boot monitoring failed: {e}', 'output': output}
        
        return False, {'error': 'Unknown boot failure', 'output': ''.join(boot_output)}
    
    async def _cleanup(self):
        """Clean up QEMU process"""
        if self.process:
            try:
                if os.name == 'nt':
                    self.process.terminate()
                else:
                    os.killpg(os.getpgid(self.process.pid), 15)  # SIGTERM
                self.process.wait(timeout=10)
            except Exception:
                try:
                    self.process.kill()
                    self.process.wait(timeout=5)
                except Exception:
                    pass


async def main():
    import argparse
    
    parser = argparse.ArgumentParser(description="UEFI Boot Test for RustOS ISO")
    parser.add_argument("iso_path", help="Path to ISO file")
    parser.add_argument("--timeout", type=int, default=180, help="Boot timeout in seconds")
    parser.add_argument("--qemu", default="qemu-system-x86_64", help="QEMU binary path")
    parser.add_argument("--artifacts", default="artifacts", help="Artifacts directory")
    parser.add_argument("--ovmf-code", help="OVMF_CODE.fd path override")
    parser.add_argument("--ovmf-vars", help="OVMF_VARS.fd path override")
    parser.add_argument("-v", "--verbose", action="store_true", help="Verbose output")
    
    args = parser.parse_args()
    
    # Setup logging
    level = logging.DEBUG if args.verbose else logging.INFO
    logging.basicConfig(
        level=level,
        format="%(asctime)s [%(levelname)s] %(message)s",
        handlers=[
            logging.StreamHandler(),
            logging.FileHandler("uefi_boot_test.log")
        ]
    )
    
    # Run test
    tester = UefiBootTester(
        iso_path=args.iso_path,
        qemu_bin=args.qemu,
        timeout=args.timeout,
        artifacts_dir=Path(args.artifacts),
        ovmf_code=args.ovmf_code,
        ovmf_vars=args.ovmf_vars,
    )
    
    result = await tester.run()
    
    if result.success:
        print(f"\n✓ UEFI Boot Test PASSED (boot time: {result.boot_time:.1f}s)")
        print(f"  Serial log: {result.serial_log}")
        sys.exit(0)
    else:
        print(f"\n✗ UEFI Boot Test FAILED: {result.error}")
        if result.serial_log:
            print(f"  Serial log: {result.serial_log}")
        sys.exit(1)


if __name__ == "__main__":
    asyncio.run(main())