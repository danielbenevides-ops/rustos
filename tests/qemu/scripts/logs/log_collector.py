#!/usr/bin/env python3
"""
Log Collector for QEMU VMs
Collects and analyzes logs from VM and host
"""

import logging
import paramiko
import time
import json
import re
import os
from pathlib import Path
from typing import Dict, List, Optional, Any
from dataclasses import dataclass, asdict
from datetime import datetime

logger = logging.getLogger(__name__)


@dataclass
class LogEntry:
    """Structured log entry"""
    timestamp: str
    level: str
    source: str
    message: str
    raw: str


class LogCollector:
    """Collects and analyzes logs from VM"""

    def __init__(self, config: Dict):
        self.config = config
        self.test_config = config['test']
        self.logging_config = config['logging']
        self.ssh_client: Optional[paramiko.SSHClient] = None

    def collect_logs(self, vm_id: str, artifacts_dir: Path, vm_conn: Optional[Dict] = None) -> Dict:
        """Collect all logs from VM and host"""
        logger.info(f"[{vm_id}] Collecting logs...")
        start_time = time.time()

        logs_dir = artifacts_dir / "logs"
        logs_dir.mkdir(parents=True, exist_ok=True)

        collected = {
            'vm_id': vm_id,
            'collection_time': datetime.now().isoformat(),
            'duration': 0,
            'logs': {}
        }

        # Collect host-side logs (QEMU serial log)
        serial_log = artifacts_dir.parent / f"{vm_id}" / "serial.log"
        if serial_log.exists():
            collected['logs']['serial'] = self._process_log_file(serial_log, 'serial')

        # Collect VM-side logs via SSH
        if vm_conn and self._connect_ssh(vm_conn):
            try:
                # System logs
                collected['logs']['journal'] = self._collect_journal_logs()
                collected['logs']['dmesg'] = self._collect_dmesg()
                collected['logs']['messages'] = self._collect_messages()

                # Service logs
                collected['logs']['services'] = self._collect_service_logs()

                # Boot logs
                collected['logs']['boot'] = self._collect_boot_logs()

                # Network logs
                collected['logs']['network'] = self._collect_network_logs()

                # Package logs
                collected['logs']['packages'] = self._collect_package_logs()

            finally:
                self._disconnect_ssh()

        # Analyze collected logs
        collected['analysis'] = self._analyze_logs(collected['logs'])

        # Save collected logs
        self._save_logs(collected, logs_dir)

        collected['duration'] = time.time() - start_time
        logger.info(f"[{vm_id}] Log collection completed in {collected['duration']:.1f}s")

        return collected

    def _connect_ssh(self, vm_conn: Dict) -> bool:
        """Establish SSH connection"""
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
            logger.warning(f"SSH connection failed for log collection: {e}")
            return False

    def _disconnect_ssh(self):
        if self.ssh_client:
            self.ssh_client.close()
            self.ssh_client = None

    def _run_cmd(self, cmd: str, timeout: int = 30) -> Tuple[int, str, str]:
        """Run command via SSH"""
        if not self.ssh_client:
            return -1, "", "Not connected"
        stdin, stdout, stderr = self.ssh_client.exec_command(cmd, timeout=timeout)
        output = stdout.read().decode('utf-8', errors='replace')
        error = stderr.read().decode('utf-8', errors='replace')
        exit_code = stdout.channel.recv_exit_status()
        return exit_code, output, error

    def _process_log_file(self, log_path: Path, source: str) -> Dict:
        """Process a log file"""
        try:
            with open(log_path, 'r', encoding='utf-8', errors='replace') as f:
                lines = f.readlines()

            return {
                'source': source,
                'file': str(log_path),
                'size': log_path.stat().st_size,
                'line_count': len(lines),
                'entries': self._parse_log_lines(lines, source)
            }
        except Exception as e:
            return {'source': source, 'error': str(e)}

    def _parse_log_lines(self, lines: List[str], source: str) -> List[Dict]:
        """Parse log lines into structured entries"""
        entries = []
        for i, line in enumerate(lines):
            entry = self._parse_single_line(line.strip(), source)
            if entry:
                entries.append(entry)
        return entries

    def _parse_single_line(self, line: str, source: str) -> Optional[Dict]:
        """Parse a single log line"""
        # Try syslog format: "Mar 15 10:30:45 hostname service[pid]: message"
        syslog_pattern = r'^(\w{3}\s+\d{1,2}\s+\d{2}:\d{2}:\d{2})\s+(\S+)\s+(.+)$'
        match = re.match(syslog_pattern, line)
        if match:
            timestamp, host, rest = match.groups()
            # Extract service and message
            svc_match = re.match(r'(\S+?)(?:\[\d+\])?:\s*(.*)', rest)
            if svc_match:
                service, message = svc_match.groups()
                level = self._extract_level(message)
                return {
                    'timestamp': timestamp,
                    'level': level,
                    'source': service,
                    'message': message,
                    'raw': line
                }

        # Try systemd journal format
        # Just return basic entry
        level = self._extract_level(line)
        return {
            'timestamp': datetime.now().isoformat(),
            'level': level,
            'source': source,
            'message': line[:500],
            'raw': line
        }

    def _extract_level(self, message: str) -> str:
        """Extract log level from message"""
        message_lower = message.lower()
        if any(kw in message_lower for kw in ['error', 'err ', 'fail', 'fatal', 'panic']):
            return 'ERROR'
        elif any(kw in message_lower for kw in ['warn', 'warning']):
            return 'WARN'
        elif any(kw in message_lower for kw in ['info', 'starting', 'started', 'ok']):
            return 'INFO'
        elif any(kw in message_lower for kw in ['debug', 'trace']):
            return 'DEBUG'
        return 'INFO'

    def _collect_journal_logs(self) -> Dict:
        """Collect systemd journal logs"""
        exit_code, output, error = self._run_cmd(
            "journalctl --no-pager -n 500 --output=short-iso", timeout=30
        )
        return {
            'exit_code': exit_code,
            'entries': self._parse_log_lines(output.split('\n'), 'journal'),
            'error': error if exit_code != 0 else None
        }

    def _collect_dmesg(self) -> Dict:
        """Collect kernel ring buffer"""
        exit_code, output, error = self._run_cmd("dmesg -T", timeout=10)
        return {
            'exit_code': exit_code,
            'entries': self._parse_log_lines(output.split('\n'), 'dmesg'),
            'error': error if exit_code != 0 else None
        }

    def _collect_messages(self) -> Dict:
        """Collect /var/log/messages"""
        exit_code, output, error = self._run_cmd("cat /var/log/messages 2>/dev/null | tail -500", timeout=10)
        return {
            'exit_code': exit_code,
            'entries': self._parse_log_lines(output.split('\n'), 'messages'),
            'error': error if exit_code != 0 else None
        }

    def _collect_service_logs(self) -> Dict:
        """Collect service-specific logs"""
        services = ['runit', 'udevd', 'dhcpcd', 'sshd', 'ntpd']
        service_logs = {}

        for svc in services:
            exit_code, output, error = self._run_cmd(
                f"journalctl -u {svc} --no-pager -n 100", timeout=10
            )
            service_logs[svc] = {
                'exit_code': exit_code,
                'entries': self._parse_log_lines(output.split('\n'), svc),
                'error': error if exit_code != 0 else None
            }

        return service_logs

    def _collect_boot_logs(self) -> Dict:
        """Collect boot-related logs"""
        exit_code, output, error = self._run_cmd(
            "journalctl -b --no-pager -n 200", timeout=15
        )
        return {
            'exit_code': exit_code,
            'entries': self._parse_log_lines(output.split('\n'), 'boot'),
            'error': error if exit_code != 0 else None
        }

    def _collect_network_logs(self) -> Dict:
        """Collect network logs"""
        logs = {}

        # dhcpcd logs
        exit_code, output, error = self._run_cmd(
            "journalctl -u dhcpcd --no-pager -n 100", timeout=10
        )
        logs['dhcpcd'] = {
            'exit_code': exit_code,
            'entries': self._parse_log_lines(output.split('\n'), 'dhcpcd'),
            'error': error if exit_code != 0 else None
        }

        # Network interface logs
        exit_code, output, error = self._run_cmd(
            "dmesg -T | grep -i -e eth -e net -e dhcp -e ipv", timeout=10
        )
        logs['kernel_network'] = {
            'exit_code': exit_code,
            'entries': self._parse_log_lines(output.split('\n'), 'kernel_network'),
            'error': error if exit_code != 0 else None
        }

        return logs

    def _collect_package_logs(self) -> Dict:
        """Collect package manager logs"""
        exit_code, output, error = self._run_cmd(
            "cat /var/log/xbps.log 2>/dev/null | tail -200", timeout=10
        )
        return {
            'exit_code': exit_code,
            'entries': self._parse_log_lines(output.split('\n'), 'xbps'),
            'error': error if exit_code != 0 else None
        }

    def _analyze_logs(self, logs: Dict) -> Dict:
        """Analyze collected logs for issues"""
        analysis = {
            'total_entries': 0,
            'error_count': 0,
            'warn_count': 0,
            'critical_issues': [],
            'service_failures': [],
            'boot_issues': [],
            'network_issues': [],
            'package_issues': []
        }

        for source, log_data in logs.items():
            if not isinstance(log_data, dict) or 'entries' not in log_data:
                continue

            entries = log_data.get('entries', [])
            analysis['total_entries'] += len(entries)

            for entry in entries:
                level = entry.get('level', 'INFO')
                if level == 'ERROR':
                    analysis['error_count'] += 1
                    self._categorize_error(entry, analysis)
                elif level == 'WARN':
                    analysis['warn_count'] += 1

        return analysis

    def _categorize_error(self, entry: Dict, analysis: Dict):
        """Categorize error entries"""
        message = entry.get('message', '').lower()
        source = entry.get('source', '').lower()

        # Service failures
        if any(svc in source for svc in ['runit', 'udevd', 'dhcpcd', 'sshd', 'ntpd', 'systemd']):
            analysis['service_failures'].append(entry)

        # Boot issues
        if any(kw in message for kw in ['boot', 'init', 'kernel', 'filesystem', 'mount', 'fsck']):
            analysis['boot_issues'].append(entry)

        # Network issues
        if any(kw in message for kw in ['network', 'dhcp', 'dns', 'connection', 'timeout', 'unreachable', 'eth0', 'wlan']):
            analysis['network_issues'].append(entry)

        # Package issues
        if any(kw in message for kw in ['xbps', 'package', 'install', 'remove', 'update', 'repository', 'signature']):
            analysis['package_issues'].append(entry)

        # Critical issues
        if any(kw in message for kw in ['panic', 'fatal', 'emergency', 'segfault', 'oops', 'crash']):
            analysis['critical_issues'].append(entry)

    def _save_logs(self, collected: Dict, logs_dir: Path):
        """Save collected logs to files"""
        # Save full JSON
        json_file = logs_dir / "collected_logs.json"
        with open(json_file, 'w') as f:
            json.dump(collected, f, indent=2, default=str)

        # Save analysis
        analysis_file = logs_dir / "log_analysis.json"
        with open(analysis_file, 'w') as f:
            json.dump(collected.get('analysis', {}), f, indent=2, default=str)

        # Save human-readable summary
        summary_file = logs_dir / "log_summary.txt"
        with open(summary_file, 'w') as f:
            f.write(f"Log Collection Summary\n")
            f.write(f"========================\n")
            f.write(f"VM: {collected['vm_id']}\n")
            f.write(f"Time: {collected['collection_time']}\n")
            f.write(f"Duration: {collected['duration']:.1f}s\n\n")

            analysis = collected.get('analysis', {})
            f.write(f"Total Entries: {analysis.get('total_entries', 0)}\n")
            f.write(f"Errors: {analysis.get('error_count', 0)}\n")
            f.write(f"Warnings: {analysis.get('warn_count', 0)}\n\n")

            for category in ['critical_issues', 'service_failures', 'boot_issues', 'network_issues', 'package_issues']:
                issues = analysis.get(category, [])
                if issues:
                    f.write(f"{category.replace('_', ' ').title()} ({len(issues)}):\n")
                    for issue in issues[:10]:  # Top 10
                        f.write(f"  [{issue.get('level')}] {issue.get('source')}: {issue.get('message')[:100]}\n")
                    f.write("\n")

    def get_log_stats(self, artifacts_dir: Path) -> Dict:
        """Get statistics about collected logs"""
        logs_dir = artifacts_dir / "logs"
        if not logs_dir.exists():
            return {}

        stats = {}
        for log_file in logs_dir.glob("*.json"):
            try:
                with open(log_file, 'r') as f:
                    data = json.load(f)
                stats[log_file.stem] = {
                    'size': log_file.stat().st_size,
                    'keys': list(data.keys()) if isinstance(data, dict) else []
                }
            except Exception:
                pass

        return stats