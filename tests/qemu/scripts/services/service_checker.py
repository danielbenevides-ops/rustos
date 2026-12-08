#!/usr/bin/env python3
"""
Service Status Verification for QEMU VMs
Checks runit, udevd, dhcpcd and other services
"""

import logging
import paramiko
import time
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, Tuple, Optional, List

logger = logging.getLogger(__name__)


@dataclass
class ServiceStatus:
    """Service status information"""
    name: str
    running: bool
    pid: Optional[int] = None
    details: str = ""
    error: Optional[str] = None


class ServiceChecker:
    """Checks service status inside VM via SSH"""

    def __init__(self, config: Dict, vm_id: str, artifacts_dir: Path):
        self.config = config
        self.vm_id = vm_id
        self.artifacts_dir = artifacts_dir
        self.test_config = config['test']
        self.services_config = config['services']
        self.ssh_client: Optional[paramiko.SSHClient] = None

    def connect(self, vm_conn: Dict) -> bool:
        """Establish SSH connection to VM"""
        max_retries = self.test_config['retries']['max_attempts']
        delay = self.test_config['retries']['delay']

        for attempt in range(max_retries):
            try:
                self.ssh_client = paramiko.SSHClient()
                self.ssh_client.set_missing_host_key_policy(paramiko.AutoAddPolicy())
                self.ssh_client.connect(
                    hostname=vm_conn['ssh_host'],
                    port=vm_conn['ssh_port'],
                    username='root',
                    password='',  # No password for test VMs
                    key_filename=None,
                    timeout=10,
                    allow_agent=False,
                    look_for_keys=False
                )
                logger.info(f"[{self.vm_id}] SSH connected on attempt {attempt + 1}")
                return True
            except Exception as e:
                logger.warning(f"[{self.vm_id}] SSH connection attempt {attempt + 1} failed: {e}")
                if attempt < max_retries - 1:
                    time.sleep(delay)

        return False

    def disconnect(self):
        """Close SSH connection"""
        if self.ssh_client:
            self.ssh_client.close()
            self.ssh_client = None

    def check_service(self, vm_conn: Dict, service_def: Dict) -> Tuple[bool, Dict]:
        """Check a single service"""
        name = service_def['name']
        check_cmd = service_def['check_cmd']
        expected_state = service_def.get('expected_state', 'running')
        timeout = service_def.get('timeout', 30)

        if not self.connect(vm_conn):
            return False, {'error': 'SSH connection failed', 'service': name}

        try:
            start_time = time.time()
            result = self._check_service_impl(name, check_cmd, expected_state, timeout)
            result['check_duration'] = time.time() - start_time
            return result.running, result.__dict__
        except Exception as e:
            return False, {'error': str(e), 'service': name}
        finally:
            self.disconnect()

    def _check_service_impl(self, name: str, check_cmd: str,
                            expected_state: str, timeout: float) -> ServiceStatus:
        """Implementation of service check"""
        status = ServiceStatus(name=name, running=False)

        try:
            stdin, stdout, stderr = self.ssh_client.exec_command(check_cmd, timeout=timeout)
            output = stdout.read().decode('utf-8', errors='replace').strip()
            error = stderr.read().decode('utf-8', errors='replace').strip()
            exit_code = stdout.channel.recv_exit_status()

            status.details = output

            if name == 'runit':
                status = self._parse_runit_status(output, exit_code)
            elif name == 'udevd':
                status = self._parse_udevd_status(output, exit_code)
            elif name == 'dhcpcd':
                status = self._parse_dhcpcd_status(output, exit_code)
            elif name == 'sshd':
                status = self._parse_sshd_status(output, exit_code)
            elif name == 'ntpd':
                status = self._parse_ntpd_status(output, exit_code)
            else:
                # Generic check
                status.running = (exit_code == 0 and expected_state.lower() in output.lower())

        except Exception as e:
            status.error = str(e)

        return status

    def _parse_runit_status(self, output: str, exit_code: int) -> ServiceStatus:
        """Parse runit service status"""
        status = ServiceStatus(name='runit', running=False)

        if exit_code != 0:
            status.error = f"sv command failed with exit code {exit_code}"
            return status

        lines = output.strip().split('\n')
        all_running = True
        services = []

        for line in lines:
            line = line.strip()
            if not line:
                continue
            # Format: "run: service_name: (pid 123) 45s"
            match = re.match(r'(run|down|fail):\s+(\S+):\s+\(pid\s+(\d+)\)', line)
            if match:
                state, svc_name, pid = match.groups()
                svc_running = (state == 'run')
                services.append({'name': svc_name, 'state': state, 'pid': int(pid), 'running': svc_running})
                if not svc_running:
                    all_running = False

        status.running = all_running and len(services) > 0
        status.details = f"Services: {services}"
        if not status.running:
            status.error = "Not all runit services are running"

        return status

    def _parse_udevd_status(self, output: str, exit_code: int) -> ServiceStatus:
        """Parse udevd status"""
        status = ServiceStatus(name='udevd', running=False)

        if exit_code != 0:
            status.error = f"udevd check failed with exit code {exit_code}"
            return status

        # Look for udevd process
        lines = output.strip().split('\n')
        udevd_pids = []

        for line in lines:
            if 'udevd' in line and 'grep' not in line:
                parts = line.split()
                if len(parts) >= 2:
                    try:
                        pid = int(parts[1])
                        udevd_pids.append(pid)
                    except ValueError:
                        pass

        status.running = len(udevd_pids) > 0
        status.pid = udevd_pids[0] if udevd_pids else None
        status.details = f"udevd PIDs: {udevd_pids}"

        if not status.running:
            status.error = "udevd process not found"

        return status

    def _parse_dhcpcd_status(self, output: str, exit_code: int) -> ServiceStatus:
        """Parse dhcpcd status"""
        status = ServiceStatus(name='dhcpcd', running=False)

        if exit_code != 0:
            status.error = f"dhcpcd check failed with exit code {exit_code}"
            return status

        lines = output.strip().split('\n')
        dhcpcd_pids = []

        for line in lines:
            if 'dhcpcd' in line and 'grep' not in line:
                parts = line.split()
                if len(parts) >= 2:
                    try:
                        pid = int(parts[1])
                        dhcpcd_pids.append(pid)
                    except ValueError:
                        pass

        status.running = len(dhcpcd_pids) > 0
        status.pid = dhcpcd_pids[0] if dhcpcd_pids else None
        status.details = f"dhcpcd PIDs: {dhcpcd_pids}"

        if not status.running:
            status.error = "dhcpcd process not found"

        return status

    def _parse_sshd_status(self, output: str, exit_code: int) -> ServiceStatus:
        """Parse sshd status"""
        status = ServiceStatus(name='sshd', running=False)

        lines = output.strip().split('\n')
        sshd_pids = []

        for line in lines:
            if 'sshd' in line and 'grep' not in line:
                parts = line.split()
                if len(parts) >= 2:
                    try:
                        pid = int(parts[1])
                        sshd_pids.append(pid)
                    except ValueError:
                        pass

        status.running = len(sshd_pids) > 0
        status.pid = sshd_pids[0] if sshd_pids else None
        status.details = f"sshd PIDs: {sshd_pids}"

        return status

    def _parse_ntpd_status(self, output: str, exit_code: int) -> ServiceStatus:
        """Parse ntpd status"""
        status = ServiceStatus(name='ntpd', running=False)

        lines = output.strip().split('\n')
        ntpd_pids = []

        for line in lines:
            if 'ntpd' in line and 'grep' not in line:
                parts = line.split()
                if len(parts) >= 2:
                    try:
                        pid = int(parts[1])
                        ntpd_pids.append(pid)
                    except ValueError:
                        pass

        status.running = len(ntpd_pids) > 0
        status.pid = ntpd_pids[0] if ntpd_pids else None
        status.details = f"ntpd PIDs: {ntpd_pids}"

        return status

    def check_all_services(self, vm_conn: Dict) -> List[Tuple[bool, Dict]]:
        """Check all configured services"""
        results = []

        for svc in self.services_config.required:
            results.append(self.check_service(vm_conn, svc))

        for svc in self.services_config.optional:
            results.append(self.check_service(vm_conn, svc))

        return results

    def get_service_logs(self, service_name: str, lines: int = 100) -> str:
        """Get service logs via journalctl or log files"""
        if not self.ssh_client:
            return "Not connected"

        try:
            # Try journalctl first
            cmd = f"journalctl -u {service_name} -n {lines} --no-pager"
            stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=10)
            output = stdout.read().decode('utf-8', errors='replace')

            if output.strip():
                return output

            # Fallback to log files
            cmd = f"tail -n {lines} /var/log/{service_name}.log 2>/dev/null || tail -n {lines} /var/log/messages 2>/dev/null | grep {service_name}"
            stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=10)
            return stdout.read().decode('utf-8', errors='replace')

        except Exception as e:
            return f"Failed to get logs: {e}"