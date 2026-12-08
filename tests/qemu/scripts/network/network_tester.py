#!/usr/bin/env python3
"""
Network Connectivity Tests for QEMU VMs
Tests ping, DNS, HTTP, and interface configuration
"""

import logging
import paramiko
import time
import json
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, Tuple, Optional, List

logger = logging.getLogger(__name__)


@dataclass
class NetworkTestResult:
    """Network test result"""
    test_name: str
    success: bool
    details: Dict
    error: Optional[str] = None


class NetworkTester:
    """Tests network connectivity inside VM"""

    def __init__(self, config: Dict, vm_id: str, artifacts_dir: Path):
        self.config = config
        self.vm_id = vm_id
        self.artifacts_dir = artifacts_dir
        self.test_config = config['test']
        self.network_config = config['network']
        self.ssh_client: Optional[paramiko.SSHClient] = None

    def connect(self, vm_conn: Dict) -> bool:
        """Establish SSH connection"""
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
                    password='',
                    timeout=10,
                    allow_agent=False,
                    look_for_keys=False
                )
                return True
            except Exception as e:
                logger.warning(f"[{self.vm_id}] SSH connection attempt {attempt + 1} failed: {e}")
                if attempt < max_retries - 1:
                    time.sleep(delay)
        return False

    def disconnect(self):
        if self.ssh_client:
            self.ssh_client.close()
            self.ssh_client = None

    def test_connectivity(self, vm_conn: Dict, test_def: Dict) -> Tuple[bool, Dict]:
        """Run a single connectivity test"""
        test_type = test_def['type']
        target = test_def['target']
        timeout = test_def.get('timeout', 10)

        if not self.connect(vm_conn):
            return False, {'error': 'SSH connection failed', 'test': test_type, 'target': target}

        try:
            start_time = time.time()

            if test_type == 'ping':
                success, details = self._test_ping(target, test_def.get('count', 3), timeout)
            elif test_type == 'dns':
                success, details = self._test_dns(target, timeout)
            elif test_type == 'http':
                success, details = self._test_http(target, test_def.get('expected_status', 200), timeout)
            elif test_type == 'tcp':
                success, details = self._test_tcp(target, test_def.get('port', 80), timeout)
            else:
                success, details = False, {'error': f'Unknown test type: {test_type}'}

            details['duration'] = time.time() - start_time
            return success, details

        except Exception as e:
            return False, {'error': str(e), 'test': test_type, 'target': target}
        finally:
            self.disconnect()

    def _test_ping(self, target: str, count: int, timeout: int) -> Tuple[bool, Dict]:
        """Test ping connectivity"""
        cmd = f"ping -c {count} -W {timeout} {target}"
        stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=timeout + 5)
        output = stdout.read().decode('utf-8', errors='replace')
        error = stderr.read().decode('utf-8', errors='replace')
        exit_code = stdout.channel.recv_exit_status()

        # Parse ping output
        packet_loss = 100
        avg_rtt = 0

        for line in output.split('\n'):
            if 'packet loss' in line:
                match = re.search(r'(\d+)% packet loss', line)
                if match:
                    packet_loss = int(match.group(1))
            elif 'rtt min/avg/max' in line or 'round-trip' in line:
                match = re.search(r'(\d+\.\d+)/(\d+\.\d+)/(\d+\.\d+)', line)
                if match:
                    avg_rtt = float(match.group(2))

        success = (exit_code == 0 and packet_loss < 100)
        details = {
            'target': target,
            'packets_sent': count,
            'packet_loss_pct': packet_loss,
            'avg_rtt_ms': avg_rtt,
            'output': output,
            'error_output': error
        }

        return success, details

    def _test_dns(self, target: str, timeout: int) -> Tuple[bool, Dict]:
        """Test DNS resolution"""
        cmd = f"dig +short {target} A"
        stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=timeout)
        output = stdout.read().decode('utf-8', errors='replace').strip()
        exit_code = stdout.channel.recv_exit_status()

        # Also test with getent
        cmd2 = f"getent hosts {target}"
        stdin, stdout, stderr = self.ssh_client.exec_command(cmd2, timeout=timeout)
        output2 = stdout.read().decode('utf-8', errors='replace').strip()

        ips = [line for line in output.split('\n') if line.strip()]
        success = (exit_code == 0 and len(ips) > 0)

        details = {
            'target': target,
            'resolved_ips': ips,
            'getent_output': output2,
            'success': success
        }

        return success, details

    def _test_http(self, url: str, expected_status: int, timeout: int) -> Tuple[bool, Dict]:
        """Test HTTP/HTTPS connectivity"""
        # Use curl for HTTP test
        cmd = f"curl -s -o /dev/null -w '%{{http_code}}' --max-time {timeout} {url}"
        stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=timeout + 5)
        output = stdout.read().decode('utf-8', errors='replace').strip()
        error = stderr.read().decode('utf-8', errors='replace').strip()
        exit_code = stdout.channel.recv_exit_status()

        try:
            status_code = int(output) if output.isdigit() else 0
        except ValueError:
            status_code = 0

        success = (exit_code == 0 and status_code == expected_status)

        details = {
            'url': url,
            'expected_status': expected_status,
            'actual_status': status_code,
            'curl_exit_code': exit_code,
            'curl_error': error,
            'success': success
        }

        return success, details

    def _test_tcp(self, host: str, port: int, timeout: int) -> Tuple[bool, Dict]:
        """Test TCP connectivity"""
        cmd = f"timeout {timeout} bash -c 'cat < /dev/null > /dev/tcp/{host}/{port}'"
        stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=timeout + 2)
        exit_code = stdout.channel.recv_exit_status()

        success = (exit_code == 0)

        details = {
            'host': host,
            'port': port,
            'connected': success,
            'exit_code': exit_code
        }

        return success, details

    def test_interface(self, vm_conn: Dict, iface_def: Dict) -> Tuple[bool, Dict]:
        """Test network interface configuration"""
        iface_name = iface_def['name']
        expect_ip = iface_def.get('expect_ip', True)
        dhcp = iface_def.get('dhcp', True)

        if not self.connect(vm_conn):
            return False, {'error': 'SSH connection failed', 'interface': iface_name}

        try:
            # Get interface info
            cmd = f"ip -j addr show {iface_name}"
            stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=10)
            output = stdout.read().decode('utf-8', errors='replace')
            exit_code = stdout.channel.recv_exit_status()

            if exit_code != 0:
                # Try legacy ifconfig
                cmd = f"ifconfig {iface_name}"
                stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=10)
                output = stdout.read().decode('utf-8', errors='replace')
                exit_code = stdout.channel.recv_exit_status()

            details = {
                'interface': iface_name,
                'exists': exit_code == 0,
                'output': output
            }

            if exit_code != 0:
                details['error'] = f"Interface {iface_name} not found"
                return False, details

            # Parse IP addresses
            ips = []
            try:
                import json as json_lib
                data = json_lib.loads(output)
                for iface in data:
                    for addr in iface.get('addr_info', []):
                        if addr.get('family') == 'inet':
                            ips.append(addr.get('local'))
            except Exception:
                # Parse text output
                for line in output.split('\n'):
                    if 'inet ' in line:
                        parts = line.strip().split()
                        for i, part in enumerate(parts):
                            if part == 'inet' and i + 1 < len(parts):
                                ips.append(parts[i + 1].split('/')[0])

            details['ipv4_addresses'] = ips
            details['has_ip'] = len(ips) > 0

            success = details['exists']
            if expect_ip:
                success = success and details['has_ip']

            # Check DHCP lease if expected
            if dhcp and details['has_ip']:
                cmd = f"cat /var/lib/dhcpcd/dhcpcd-{iface_name}.lease 2>/dev/null || cat /var/lib/dhcp/dhclient.{iface_name}.leases 2>/dev/null"
                stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=5)
                lease_output = stdout.read().decode('utf-8', errors='replace')
                details['dhcp_lease'] = lease_output.strip() if lease_output.strip() else "Not found"

            return success, details

        except Exception as e:
            return False, {'error': str(e), 'interface': iface_name}
        finally:
            self.disconnect()

    def get_network_info(self, vm_conn: Dict) -> Dict:
        """Get comprehensive network information"""
        if not self.connect(vm_conn):
            return {'error': 'SSH connection failed'}

        try:
            info = {}

            # Interfaces
            cmd = "ip -j addr"
            stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=10)
            info['interfaces'] = stdout.read().decode('utf-8', errors='replace')

            # Routes
            cmd = "ip -j route"
            stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=10)
            info['routes'] = stdout.read().decode('utf-8', errors='replace')

            # DNS
            cmd = "cat /etc/resolv.conf"
            stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=5)
            info['dns'] = stdout.read().decode('utf-8', errors='replace')

            # Firewall
            cmd = "iptables -L -n -v 2>/dev/null || nft list ruleset 2>/dev/null"
            stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=10)
            info['firewall'] = stdout.read().decode('utf-8', errors='replace')

            return info

        except Exception as e:
            return {'error': str(e)}
        finally:
            self.disconnect()