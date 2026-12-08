#!/usr/bin/env python3
"""
Boot Manager for QEMU VMs
Handles UEFI and BIOS boot processes
"""

import asyncio
import logging
import os
import subprocess
import time
import uuid
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, Optional, Tuple, List
import re

logger = logging.getLogger(__name__)


@dataclass
class BootResult:
    """Result of boot operation"""
    success: bool
    boot_time: float
    details: Dict
    error: Optional[str] = None


class BootManager:
    """Manages QEMU VM boot process for both BIOS and UEFI"""

    def __init__(self, config: Dict, arch: str, firmware: str, vm_id: str, artifacts_dir: Path):
        self.config = config
        self.arch = arch
        self.firmware = firmware
        self.vm_id = vm_id
        self.artifacts_dir = artifacts_dir
        self.qemu_config = config['qemu']
        self.test_config = config['test']
        self.process: Optional[subprocess.Popen] = None
        self.monitor_port = 4444 + int(uuid.uuid4().hex[:4], 16) % 1000
        self.ssh_port = 2222 + int(uuid.uuid4().hex[:4], 16) % 1000
        self.serial_log = artifacts_dir / "serial.log"
        self.boot_log = artifacts_dir / "boot.log"

    def get_qemu_cmd(self) -> List[str]:
        """Build QEMU command line"""
        qemu = self.qemu_config
        cmd = [qemu['executable'][self.arch]]

        # Machine and accelerator
        cmd.extend(['-machine', qemu['defaults']['machine']])
        cmd.extend(['-accel', qemu['defaults']['accelerator']])
        cmd.extend(['-cpu', 'host'])

        # Memory and CPU
        cmd.extend(['-m', qemu['defaults']['memory']])
        cmd.extend(['-smp', str(qemu['defaults']['cpus'])])

        # Display
        cmd.extend(['-display', qemu['defaults']['display']])

        # Serial console
        cmd.extend(['-serial', f'file:{self.serial_log}'])
        cmd.extend(['-serial', 'stdio'])

        # Monitor
        cmd.extend(['-monitor', f'tcp:127.0.0.1:{self.monitor_port},server,nowait'])

        # Firmware
        if self.firmware == 'uefi':
            cmd.extend(['-drive', f'if=pflash,format=raw,readonly=on,file={qemu["firmware"]["uefi_code"]}'])
            cmd.extend(['-drive', f'if=pflash,format=raw,file={qemu["firmware"]["uefi_vars"]}'])
        else:
            cmd.extend(['-bios', qemu['firmware']['bios']])

        # Disk
        disk_path = qemu['disks']['root_image']
        cmd.extend(['-drive', f'file={disk_path},format={qemu["disks"]["format"]},if=virtio'])

        # Seed image for cloud-init
        seed_path = qemu['disks']['seed_image']
        if Path(seed_path).exists():
            cmd.extend(['-drive', f'file={seed_path},format=raw,if=virtio,readonly=on'])

        # Network
        net_config = qemu['network']
        if net_config['backend'] == 'user':
            netdev = f'user,id=net0'
            for fwd in net_config['hostfwd']:
                netdev += f',hostfwd={fwd}'
            # Replace SSH port with our dynamic port
            netdev = netdev.replace('2222', str(self.ssh_port))
            cmd.extend(['-netdev', netdev])
            cmd.extend(['-device', 'virtio-net-pci,netdev=net0'])

        # Kernel command line
        if self.firmware == 'uefi':
            cmd.extend(['-append', qemu['boot']['uefi_kernel_cmdline']])
        else:
            cmd.extend(['-append', qemu['boot']['kernel_cmdline']])

        # RNG
        cmd.extend(['-object', 'rng-random,filename=/dev/urandom,id=rng0'])
        cmd.extend(['-device', 'virtio-rng-pci,rng=rng0'])

        return cmd

    async def boot(self) -> Tuple[bool, Dict]:
        """Boot the VM and wait for login prompt"""
        cmd = self.get_qemu_cmd()
        logger.info(f"[{self.vm_id}] Starting QEMU: {' '.join(cmd)}")

        start_time = time.time()

        try:
            # Start QEMU process
            self.process = subprocess.Popen(
                cmd,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                bufsize=1,
                creationflags=subprocess.CREATE_NEW_PROCESS_GROUP if os.name == 'nt' else 0
            )

            # Wait for boot completion
            success, details = await self._wait_for_boot(start_time)

            boot_time = time.time() - start_time
            details['boot_time'] = boot_time
            details['monitor_port'] = self.monitor_port
            details['ssh_port'] = self.ssh_port

            return success, details

        except Exception as e:
            logger.error(f"[{self.vm_id}] Boot failed: {e}")
            return False, {'error': str(e), 'boot_time': time.time() - start_time}

    async def _wait_for_boot(self, start_time: float) -> Tuple[bool, Dict]:
        """Wait for VM to boot and reach login prompt"""
        timeout = self.test_config['timeouts']['boot']
        login_timeout = self.test_config['timeouts']['login']

        boot_patterns = [
            r'login:',           # Standard login prompt
            r'# ',               # Root shell prompt
            r'\$ ',              # User shell prompt
            r'Welcome to',       # Welcome message
            r'Starting.*',       # Systemd/runit starting
        ]

        login_pattern = re.compile(r'login:|# |\$ |Welcome to')

        # Monitor serial output
        boot_output = []
        boot_completed = False
        login_detected = False

        try:
            while time.time() - start_time < timeout:
                if self.process.poll() is not None:
                    # Process ended unexpectedly
                    output = self.process.stdout.read() if self.process.stdout else ""
                    boot_output.append(output)
                    return False, {
                        'error': 'QEMU process terminated unexpectedly',
                        'output': ''.join(boot_output),
                        'exit_code': self.process.returncode
                    }

                # Read output
                if self.process.stdout:
                    line = self.process.stdout.readline()
                    if line:
                        boot_output.append(line)
                        # Check for boot completion
                        if not boot_completed:
                            for pattern in boot_patterns:
                                if re.search(pattern, line):
                                    boot_completed = True
                                    details = {
                                        'boot_detected_at': time.time() - start_time,
                                        'boot_line': line.strip()
                                    }
                                    logger.info(f"[{self.vm_id}] Boot detected: {line.strip()}")

                        # Check for login prompt
                        if boot_completed and not login_detected:
                            if login_pattern.search(line):
                                login_detected = True
                                details['login_detected_at'] = time.time() - start_time
                                details['login_line'] = line.strip()
                                logger.info(f"[{self.vm_id}] Login prompt detected: {line.strip()}")

                                # Send newline to get fresh prompt
                                if self.process.stdin:
                                    self.process.stdin.write('\n')
                                    self.process.stdin.flush()

                                # Wait a bit more for stable prompt
                                await asyncio.sleep(2)
                                return True, details

                await asyncio.sleep(0.1)

            # Timeout
            output = ''.join(boot_output)
            if not boot_completed:
                return False, {'error': 'Boot timeout - no boot signs detected', 'output': output}
            elif not login_detected:
                return False, {'error': 'Login timeout - boot completed but no login prompt', 'output': output}

        except Exception as e:
            return False, {'error': f'Boot monitoring failed: {e}', 'output': ''.join(boot_output)}

        return False, {'error': 'Unknown boot failure', 'output': ''.join(boot_output)}

    def get_connection_info(self) -> Dict:
        """Get VM connection information"""
        return {
            'vm_id': self.vm_id,
            'arch': self.arch,
            'firmware': self.firmware,
            'ssh_host': '127.0.0.1',
            'ssh_port': self.ssh_port,
            'monitor_host': '127.0.0.1',
            'monitor_port': self.monitor_port,
            'serial_log': str(self.serial_log),
            'artifacts_dir': str(self.artifacts_dir)
        }

    def send_command(self, command: str, wait: float = 1.0) -> str:
        """Send command to VM via serial console"""
        if not self.process or not self.process.stdin:
            return ""

        try:
            self.process.stdin.write(command + '\n')
            self.process.stdin.flush()
            time.sleep(wait)
            return ""
        except Exception as e:
            logger.error(f"[{self.vm_id}] Failed to send command: {e}")
            return ""

    def shutdown(self):
        """Gracefully shutdown VM"""
        if self.process:
            try:
                # Try graceful shutdown via monitor
                import socket
                sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                sock.settimeout(5)
                sock.connect(('127.0.0.1', self.monitor_port))
                sock.send(b'system_powerdown\n')
                sock.close()

                # Wait for process to exit
                self.process.wait(timeout=30)
            except Exception:
                # Force kill
                try:
                    if os.name == 'nt':
                        self.process.terminate()
                    else:
                        os.killpg(os.getpgid(self.process.pid), signal.SIGTERM)
                    self.process.wait(timeout=10)
                except Exception:
                    self.process.kill()
                    self.process.wait()

    def __del__(self):
        self.shutdown()