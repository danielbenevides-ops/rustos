#!/usr/bin/env python3
"""
UEFI Boot ISO Test for RustOS
Boots the RustOS ISO with OVMF UEFI firmware and verifies boot to prompt.
Captures boot log and saves it to artifacts directory.
Runs without admin/root privileges using WHPX/KVM/TCG acceleration.

Usage:
    python3 uefi_boot_iso_test.py <iso_path> [--timeout SECONDS] [--artifacts DIR] [--config PATH]
"""

import argparse
import asyncio
import logging
import os
import sys
import time
import uuid
import yaml
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Tuple


# Configure logging
logging.basicConfig(
    level=logging.INFO,
    format="%(asctime)s [%(levelname)s] %(message)s",
    handlers=[logging.StreamHandler()]
)
logger = logging.getLogger(__name__)


@dataclass
class BootResult:
    """Result of UEFI boot test"""
    success: bool
    boot_time: float
    details: Dict = field(default_factory=dict)
    error: Optional[str] = None
    serial_log_path: Optional[str] = None
    boot_log_path: Optional[str] = None


class UefiIsoBootTester:
    """Tests UEFI boot of RustOS ISO with OVMF firmware"""
    
    # Common OVMF firmware paths (Windows, Linux, WSL)
    OVMF_CODE_PATHS = [
        Path("C:/Program Files/qemu/share/qemu/OVMF_CODE.fd"),
        Path("/mnt/c/Program Files/qemu/share/qemu/OVMF_CODE.fd"),
        Path("/usr/share/OVMF/OVMF_CODE.fd"),
        Path("/usr/share/edk2/ovmf/OVMF_CODE.fd"),
        Path("/usr/share/edk2/x64/OVMF_CODE.fd"),
        Path("/usr/share/qemu/OVMF_CODE.fd"),
    ]
    
    OVMF_VARS_PATHS = [
        Path("C:/Program Files/qemu/share/qemu/OVMF_VARS.fd"),
        Path("/mnt/c/Program Files/qemu/share/qemu/OVMF_VARS.fd"),
        Path("/usr/share/OVMF/OVMF_VARS.fd"),
        Path("/usr/share/edk2/ovmf/OVMF_VARS.fd"),
        Path("/usr/share/edk2/x64/OVMF_VARS.fd"),
        Path("/usr/share/qemu/OVMF_VARS.fd"),
    ]
    
    def __init__(
        self,
        iso_path: str,
        config_path: Optional[str] = None,
        timeout: int = 180,
        artifacts_dir: Optional[str] = None,
        qemu_bin: Optional[str] = None,
        ovmf_code: Optional[str] = None,
        ovmf_vars: Optional[str] = None,
    ):
        self.iso_path = Path(iso_path)
        self.timeout = timeout
        self.qemu_bin = qemu_bin or "qemu-system-x86_64"
        
        # Load configuration
        self.config = self._load_config(config_path)
        
        # Artifacts directory
        if artifacts_dir:
            self.artifacts_dir = Path(artifacts_dir)
        else:
            self.artifacts_dir = Path(self.config.get('test', {}).get('artifacts', {}).get('base_dir', 
                "H:/rustos/tests/qemu/artifacts"))
        self.artifacts_dir.mkdir(parents=True, exist_ok=True)
        
        # Test runtime state
        self.test_id = uuid.uuid4().hex[:8]
        self.test_dir = self.artifacts_dir / f"uefi_boot_iso_{self.test_id}"
        self.test_dir.mkdir(parents=True, exist_ok=True)
        self.serial_log = self.test_dir / "serial.log"
        self.boot_log = self.test_dir / "boot.log"
        self.pid_file = self.test_dir / "qemu.pid"
        
        # Network
        self.ssh_port = 2222 + (uuid.uuid4().int % 1000)
        self.vnc_port = 5900 + (uuid.uuid4().int % 100)
        self.mac_addr = f"52:54:00:{uuid.uuid4().int % 256:02x}:{uuid.uuid4().int % 256:02x}:{uuid.uuid4().int % 256:02x}"
        
        # Find OVMF firmware
        self.ovmf_code = self._find_ovmf(ovmf_code, self.OVMF_CODE_PATHS, "OVMF_CODE")
        self.ovmf_vars = self._find_ovmf(ovmf_vars, self.OVMF_VARS_PATHS, "OVMF_VARS")
        
        # Accelerator
        self.kvm_flag = ""
        
        # Process
        self.process: Optional[asyncio.subprocess.Process] = None
        self.start_time: float = 0
        
    def _load_config(self, config_path: Optional[str]) -> Dict:
        """Load QEMU configuration from YAML"""
        if config_path and Path(config_path).exists():
            with open(config_path, 'r') as f:
                return yaml.safe_load(f)
        
        # Try default config location
        default_paths = [
            Path("H:/rustos/tests/qemu/config/qemu-config.yaml"),
            Path("tests/qemu/config/qemu-config.yaml"),
            Path(__file__).parent / "config" / "qemu-config.yaml",
        ]
        
        for path in default_paths:
            if path.exists():
                with open(path, 'r') as f:
                    return yaml.safe_load(f)
        
        # Return minimal default config
        return {
            'qemu': {
                'defaults': {
                    'memory': '2G',
                    'cpus': 2,
                    'machine': 'q35',
                    'accelerator': 'whpx',
                    'display': 'none',
                },
                'firmware': {
                    'uefi_code': str(self.OVMF_CODE_PATHS[0]),
                    'uefi_vars': str(self.OVMF_VARS_PATHS[0]),
                },
                'boot': {
                    'uefi_kernel_cmdline': 'console=ttyS0 root=/dev/vda1 rw init=/sbin/init loglevel=7',
                },
            },
            'test': {
                'timeouts': {
                    'boot': 120,
                    'login': 30,
                },
                'artifacts': {
                    'base_dir': 'H:/rustos/tests/qemu/artifacts',
                },
            },
        }
    
    def _find_ovmf(self, override: Optional[str], paths: List[Path], name: str) -> Path:
        """Find OVMF firmware file"""
        # Check override
        if override and Path(override).exists():
            logger.info(f"Using {name} from override: {override}")
            return Path(override)
        
        # Check environment variable
        env_var = f"OVMF_{name.split('_')[-1]}"  # OVMF_CODE or OVMF_VARS
        env_path = os.environ.get(env_var)
        if env_path and Path(env_path).exists():
            logger.info(f"Using {name} from env {env_var}: {env_path}")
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
                import subprocess
                result = subprocess.run(
                    [self.qemu_bin, "-accel", "help"],
                    capture_output=True, text=True, timeout=5
                )
                if "whpx" in result.stdout:
                    logger.info("Using WHPX accelerator (Windows Hypervisor Platform)")
                    return "-accel whpx"
                elif "haxm" in result.stdout:
                    logger.info("Using HAXM accelerator")
                    return "-accel haxm"
            except Exception:
                pass
            logger.warning("No hardware accelerator found, using TCG (software emulation)")
            return "-accel tcg,thread=multi"
        else:
            # Linux/macOS - check KVM
            if os.access("/dev/kvm", os.R_OK | os.W_OK):
                logger.info("Using KVM accelerator")
                return "-accel kvm"
            logger.warning("KVM not available (no /dev/kvm access), using TCG")
            return "-accel tcg,thread=multi"
    
    def build_qemu_cmd(self) -> List[str]:
        """Build QEMU command line for UEFI ISO boot"""
        self.kvm_flag = self._detect_accelerator()
        
        qemu_cfg = self.config.get('qemu', {})
        defaults = qemu_cfg.get('defaults', {})
        firmware = qemu_cfg.get('firmware', {})
        boot = qemu_cfg.get('boot', {})
        
        memory = defaults.get('memory', '2G')
        cpus = defaults.get('cpus', 2)
        machine = defaults.get('machine', 'q35')
        display = defaults.get('display', 'none')
        
        cmd = [
            self.qemu_bin,
            *self.kvm_flag.split(),
            "-m", str(memory),
            "-smp", str(cpus),
            "-machine", machine,
            "-cpu", "host",
            "-bios", str(self.ovmf_code),
            "-drive", f"if=pflash,format=raw,file={self.ovmf_vars}",
            "-cdrom", str(self.iso_path),
            "-boot", "d",
            "-netdev", f"user,id=net0,hostfwd=tcp::{self.ssh_port}-:22",
            "-device", f"virtio-net-pci,netdev=net0,mac={self.mac_addr}",
            "-serial", f"file:{self.serial_log}",
            "-display", f"vnc=:{self.vnc_port}",
            "-daemonize",
            "-pidfile", str(self.pid_file),
            "-name", "rustos-uefi-iso-boot-test",
        ]
        
        # Add kernel command line if specified
        kernel_cmdline = boot.get('uefi_kernel_cmdline')
        if kernel_cmdline:
            cmd.extend(["-append", kernel_cmdline])
        
        return cmd
    
    async def run(self) -> BootResult:
        """Run the UEFI boot test"""
        self.start_time = time.time()
        
        # Validate ISO
        if not self.iso_path.exists():
            return BootResult(
                success=False,
                boot_time=0,
                details={},
                error=f"ISO not found: {self.iso_path}"
            )
        
        logger.info(f"Starting UEFI ISO boot test for: {self.iso_path}")
        logger.info(f"Timeout: {self.timeout}s")
        logger.info(f"OVMF_CODE: {self.ovmf_code}")
        logger.info(f"OVMF_VARS: {self.ovmf_vars}")
        logger.info(f"Serial log: {self.serial_log}")
        logger.info(f"SSH port: {self.ssh_port}, VNC port: {self.vnc_port}")
        logger.info(f"Artifacts dir: {self.artifacts_dir}")
        
        # Build and run QEMU
        cmd = self.build_qemu_cmd()
        logger.info(f"QEMU command: {' '.join(cmd)}")
        
        try:
            # Start QEMU
            self.process = await asyncio.create_subprocess_exec(
                *cmd,
                stdin=asyncio.subprocess.PIPE,
                stdout=asyncio.subprocess.PIPE,
                stderr=asyncio.subprocess.STDOUT,
            )
            
            # Give QEMU time to start and write PID file
            await asyncio.sleep(2)
            
            # Get PID
            pid = None
            if self.pid_file.exists():
                pid = self.pid_file.read_text().strip()
            elif self.process.pid:
                pid = str(self.process.pid)
            
            logger.info(f"QEMU started with PID: {pid}")
            
            # Wait for boot and login prompt
            success, details = await self._wait_for_boot()
            
            boot_time = time.time() - self.start_time
            details['boot_time'] = boot_time
            details['ssh_port'] = self.ssh_port
            details['vnc_port'] = self.vnc_port
            details['pid'] = pid
            details['test_id'] = self.test_id
            
            # Copy serial log to boot log
            if self.serial_log.exists():
                self.boot_log.write_text(self.serial_log.read_text())
            
            # Copy logs to artifacts directory with timestamp
            timestamp = time.strftime("%Y%m%d_%H%M%S")
            if success:
                serial_dest = self.artifacts_dir / f"uefi_boot_iso_serial_{timestamp}.log"
                boot_dest = self.artifacts_dir / f"uefi_boot_iso_{timestamp}.log"
                logger.info(f"Test PASSED - Logs saved to {self.artifacts_dir}")
            else:
                serial_dest = self.artifacts_dir / f"uefi_boot_iso_serial_FAILED_{timestamp}.log"
                boot_dest = self.artifacts_dir / f"uefi_boot_iso_FAILED_{timestamp}.log"
                logger.error(f"Test FAILED - Logs saved to {self.artifacts_dir}")
            
            # Move logs to artifacts directory
            if self.serial_log.exists():
                self.serial_log.replace(serial_dest)
            if self.boot_log.exists():
                self.boot_log.replace(boot_dest)
            
            return BootResult(
                success=success,
                boot_time=boot_time,
                details=details,
                error=details.get('error') if not success else None,
                serial_log_path=str(serial_dest),
                boot_log_path=str(boot_dest),
            )
            
        except Exception as e:
            logger.error(f"Boot test failed: {e}")
            return BootResult(
                success=False,
                boot_time=time.time() - self.start_time,
                details={'error': str(e)},
                error=str(e)
            )
        finally:
            await self._cleanup()
    
    async def _wait_for_boot(self) -> Tuple[bool, Dict]:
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
        details = {}
        
        try:
            while time.time() - self.start_time < self.timeout:
                # Check if process died
                if self.process and self.process.returncode is not None:
                    output = ""
                    if self.serial_log.exists():
                        output = self.serial_log.read_text()
                    return False, {
                        'error': 'QEMU process terminated unexpectedly',
                        'output': output,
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
                                    details['boot_detected_at'] = time.time() - self.start_time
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
                                    details['login_detected_at'] = time.time() - self.start_time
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
        
        return False, {'error': 'Unknown boot failure'}
    
    async def _cleanup(self):
        """Clean up QEMU process"""
        if self.process:
            try:
                self.process.terminate()
                await asyncio.wait_for(self.process.wait(), timeout=10)
            except asyncio.TimeoutError:
                try:
                    self.process.kill()
                    await asyncio.wait_for(self.process.wait(), timeout=5)
                except Exception:
                    pass
            except Exception:
                pass


async def main():
    parser = argparse.ArgumentParser(
        description="UEFI Boot ISO Test for RustOS",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  python3 uefi_boot_iso_test.py rustos.iso
  python3 uefi_boot_iso_test.py rustos.iso --timeout 300 --artifacts ./results
  python3 uefi_boot_iso_test.py rustos.iso --config tests/qemu/config/qemu-config.yaml --verbose
        """
    )
    parser.add_argument("iso_path", help="Path to ISO file")
    parser.add_argument("--timeout", type=int, default=180, help="Boot timeout in seconds (default: 180)")
    parser.add_argument("--artifacts", help="Artifacts directory (default: from config)")
    parser.add_argument("--config", help="Path to qemu-config.yaml")
    parser.add_argument("--qemu", default="qemu-system-x86_64", help="QEMU binary path")
    parser.add_argument("--ovmf-code", help="OVMF_CODE.fd path override")
    parser.add_argument("--ovmf-vars", help="OVMF_VARS.fd path override")
    parser.add_argument("-v", "--verbose", action="store_true", help="Verbose output")
    
    args = parser.parse_args()
    
    if args.verbose:
        logging.getLogger().setLevel(logging.DEBUG)
    
    # Run test
    tester = UefiIsoBootTester(
        iso_path=args.iso_path,
        config_path=args.config,
        timeout=args.timeout,
        artifacts_dir=args.artifacts,
        qemu_bin=args.qemu,
        ovmf_code=args.ovmf_code,
        ovmf_vars=args.ovmf_vars,
    )
    
    result = await tester.run()
    
    if result.success:
        print(f"\n✓ UEFI Boot ISO Test PASSED (boot time: {result.boot_time:.1f}s)")
        print(f"  Serial log: {result.serial_log_path}")
        print(f"  Boot log:   {result.boot_log_path}")
        if 'login_detected_at' in result.details:
            print(f"  Login prompt at: {result.details['login_detected_at']:.1f}s")
        if 'boot_detected_at' in result.details:
            print(f"  Boot detected at: {result.details['boot_detected_at']:.1f}s")
        sys.exit(0)
    else:
        print(f"\n✗ UEFI Boot ISO Test FAILED: {result.error}")
        if result.serial_log_path:
            print(f"  Serial log: {result.serial_log_path}")
        if result.boot_log_path:
            print(f"  Boot log:   {result.boot_log_path}")
        sys.exit(1)


if __name__ == "__main__":
    asyncio.run(main())