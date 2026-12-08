#!/usr/bin/env python3
"""
XBPS Package Operations Tests for QEMU VMs
Tests install, update, query, remove operations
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
class PackageTestResult:
    """Package test result"""
    operation: str
    package: str
    success: bool
    details: Dict
    error: Optional[str] = None


class PackageTester:
    """Tests xbps package operations"""

    def __init__(self, config: Dict, vm_id: str, artifacts_dir: Path):
        self.config = config
        self.vm_id = vm_id
        self.artifacts_dir = artifacts_dir
        self.test_config = config['test']
        self.packages_config = config['packages']
        self.ssh_client: Optional[paramiko.SSHClient] = None
        self.test_packages = config['packages'].get('test_packages', ['hello', 'curl'])
        self.verify_install = config['packages'].get('verify_install', True)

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

    def test_operation(self, vm_conn: Dict, operation: str) -> Tuple[bool, Dict]:
        """Run a package operation test"""
        if not self.connect(vm_conn):
            return False, {'error': 'SSH connection failed', 'operation': operation}

        try:
            start_time = time.time()

            if operation == 'install':
                success, details = self._test_install()
            elif operation == 'update':
                success, details = self._test_update()
            elif operation == 'query':
                success, details = self._test_query()
            elif operation == 'remove':
                success, details = self._test_remove()
            elif operation == 'search':
                success, details = self._test_search()
            else:
                success, details = False, {'error': f'Unknown operation: {operation}'}

            details['duration'] = time.time() - start_time
            return success, details

        except Exception as e:
            return False, {'error': str(e), 'operation': operation}
        finally:
            self.disconnect()

    def _run_xbps(self, cmd: str, timeout: int = 120) -> Tuple[int, str, str]:
        """Run xbps command and return exit code, stdout, stderr"""
        full_cmd = f"xbps-{cmd}"
        stdin, stdout, stderr = self.ssh_client.exec_command(full_cmd, timeout=timeout)
        output = stdout.read().decode('utf-8', errors='replace')
        error = stderr.read().decode('utf-8', errors='replace')
        exit_code = stdout.channel.recv_exit_status()
        return exit_code, output, error

    def _test_install(self) -> Tuple[bool, Dict]:
        """Test package installation"""
        results = {}
        all_success = True

        # First update package index
        exit_code, output, error = self._run_xbps('install -S', timeout=60)
        results['sync'] = {
            'success': exit_code == 0,
            'output': output,
            'error': error
        }
        if exit_code != 0:
            return False, {'error': 'Failed to sync package index', 'details': results}

        # Install test packages
        for pkg in self.test_packages:
            exit_code, output, error = self._run_xbps(f'install -y {pkg}', timeout=120)
            pkg_success = exit_code == 0
            results[pkg] = {
                'success': pkg_success,
                'output': output,
                'error': error
            }
            if not pkg_success:
                all_success = False
                logger.warning(f"[{self.vm_id}] Failed to install {pkg}: {error}")

        # Verify installation if enabled
        if self.verify_install and all_success:
            verify_results = self._verify_packages_installed(self.test_packages)
            results['verify'] = verify_results
            if not verify_results['all_present']:
                all_success = False

        return all_success, {'operation': 'install', 'packages': self.test_packages, 'details': results}

    def _test_update(self) -> Tuple[bool, Dict]:
        """Test package update"""
        # Sync first
        exit_code, output, error = self._run_xbps('install -S', timeout=60)
        if exit_code != 0:
            return False, {'error': 'Failed to sync package index', 'sync_output': output, 'sync_error': error}

        # Check for updates
        exit_code, output, error = self._run_xbps('install -un', timeout=60)
        updates_available = exit_code == 0 and output.strip()

        results = {
            'sync': {'success': True},
            'updates_available': updates_available,
            'update_output': output
        }

        if updates_available:
            # Perform update
            exit_code, output, error = self._run_xbps('install -yu', timeout=180)
            results['update'] = {
                'success': exit_code == 0,
                'output': output,
                'error': error
            }
            return exit_code == 0, {'operation': 'update', 'details': results}
        else:
            results['update'] = {'success': True, 'skipped': True, 'reason': 'No updates available'}
            return True, {'operation': 'update', 'details': results}

    def _test_query(self) -> Tuple[bool, Dict]:
        """Test package query operations"""
        results = {}

        # Query installed packages
        exit_code, output, error = self._run_xbps('query -l', timeout=30)
        results['list_installed'] = {
            'success': exit_code == 0,
            'count': len(output.strip().split('\n')) if output.strip() else 0,
            'output': output[:1000]  # Truncate
        }

        # Query specific packages
        for pkg in self.test_packages:
            exit_code, output, error = self._run_xbps(f'query -p {pkg}', timeout=10)
            results[f'query_{pkg}'] = {
                'success': exit_code == 0,
                'output': output,
                'error': error
            }

        # Query package info
        for pkg in self.test_packages:
            exit_code, output, error = self._run_xbps(f'query -R {pkg}', timeout=10)
            results[f'info_{pkg}'] = {
                'success': exit_code == 0,
                'output': output,
                'error': error
            }

        # Query dependencies
        for pkg in self.test_packages:
            exit_code, output, error = self._run_xbps(f'query -x {pkg}', timeout=10)
            results[f'deps_{pkg}'] = {
                'success': exit_code == 0,
                'output': output,
                'error': error
            }

        all_success = all(r['success'] for r in results.values())
        return all_success, {'operation': 'query', 'details': results}

    def _test_remove(self) -> Tuple[bool, Dict]:
        """Test package removal"""
        results = {}
        all_success = True

        # Remove test packages in reverse order
        for pkg in reversed(self.test_packages):
            exit_code, output, error = self._run_xbps(f'remove -y {pkg}', timeout=60)
            pkg_success = exit_code == 0
            results[pkg] = {
                'success': pkg_success,
                'output': output,
                'error': error
            }
            if not pkg_success:
                all_success = False

        # Verify removal
        if self.verify_install and all_success:
            verify_results = self._verify_packages_removed(self.test_packages)
            results['verify'] = verify_results
            if not verify_results['all_removed']:
                all_success = False

        # Clean up orphans
        exit_code, output, error = self._run_xbps('remove -Oo', timeout=30)
        results['cleanup'] = {
            'success': exit_code == 0,
            'output': output,
            'error': error
        }

        return all_success, {'operation': 'remove', 'packages': self.test_packages, 'details': results}

    def _test_search(self) -> Tuple[bool, Dict]:
        """Test package search"""
        results = {}

        # Search for test packages
        for pkg in self.test_packages:
            exit_code, output, error = self._run_xbps(f'query -Rs {pkg}', timeout=30)
            results[f'search_{pkg}'] = {
                'success': exit_code == 0,
                'output': output,
                'error': error,
                'found': pkg in output
            }

        all_success = all(r['success'] for r in results.values())
        return all_success, {'operation': 'search', 'details': results}

    def _verify_packages_installed(self, packages: List[str]) -> Dict:
        """Verify packages are installed"""
        exit_code, output, error = self._run_xbps('query -l', timeout=30)
        installed = set(output.strip().split('\n')) if output.strip() else set()

        results = {}
        all_present = True
        for pkg in packages:
            # Check if package name matches (xbps-query -l outputs pkgname-version)
            present = any(pkg in line for line in installed)
            results[pkg] = {'present': present}
            if not present:
                all_present = False

        return {'all_present': all_present, 'details': results, 'installed_count': len(installed)}

    def _verify_packages_removed(self, packages: List[str]) -> Dict:
        """Verify packages are removed"""
        exit_code, output, error = self._run_xbps('query -l', timeout=30)
        installed = set(output.strip().split('\n')) if output.strip() else set()

        results = {}
        all_removed = True
        for pkg in packages:
            present = any(pkg in line for line in installed)
            results[pkg] = {'present': present}
            if present:
                all_removed = False

        return {'all_removed': all_removed, 'details': results, 'remaining_count': len(installed)}

    def get_package_db_info(self, vm_conn: Dict) -> Dict:
        """Get package database information"""
        if not self.connect(vm_conn):
            return {'error': 'SSH connection failed'}

        try:
            info = {}

            # Database stats
            exit_code, output, error = self._run_xbps('query -l', timeout=30)
            info['installed_packages'] = len(output.strip().split('\n')) if output.strip() else 0

            # Disk usage
            cmd = "du -sh /var/db/xbps 2>/dev/null"
            stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=10)
            info['db_size'] = stdout.read().decode('utf-8', errors='replace').strip()

            # Repository info
            cmd = "ls -la /var/db/xbps/ 2>/dev/null"
            stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=10)
            info['db_contents'] = stdout.read().decode('utf-8', errors='replace')

            return info

        except Exception as e:
            return {'error': str(e)}
        finally:
            self.disconnect()