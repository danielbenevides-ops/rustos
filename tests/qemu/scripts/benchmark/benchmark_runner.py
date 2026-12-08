#!/usr/bin/env python3
"""
Performance Benchmark Runner for QEMU VMs
Measures boot time, memory, disk, CPU, and network performance
"""

import logging
import paramiko
import time
import json
import statistics
from pathlib import Path
from typing import Dict, Tuple, Optional, List, Any
from dataclasses import dataclass, asdict

logger = logging.getLogger(__name__)


@dataclass
class BenchmarkResult:
    """Benchmark result"""
    metric: str
    value: float
    unit: str
    iterations: int
    raw_values: List[float]
    details: Dict


class BenchmarkRunner:
    """Runs performance benchmarks on VM"""

    def __init__(self, config: Dict):
        self.config = config
        self.benchmark_config = config['benchmark']
        self.test_config = config['test']
        self.iterations = self.benchmark_config.get('iterations', 5)
        self.warmup = self.benchmark_config.get('warmup', 1)
        self.ssh_client: Optional[paramiko.SSHClient] = None

    def run_benchmark(self, vm_conn: Dict, metric: str, boot_mgr) -> Tuple[bool, Dict]:
        """Run a specific benchmark"""
        logger.info(f"Running benchmark: {metric}")

        benchmark_methods = {
            'boot_time': self._benchmark_boot_time,
            'memory_usage': self._benchmark_memory,
            'disk_usage': self._benchmark_disk,
            'cpu_usage': self._benchmark_cpu,
            'network_throughput': self._benchmark_network,
            'boot_time_cold': lambda vm, bm: self._benchmark_boot_time(vm, bm, cold=True),
            'boot_time_warm': lambda vm, bm: self._benchmark_boot_time(vm, bm, cold=False),
        }

        if metric not in benchmark_methods:
            return False, {'error': f'Unknown benchmark metric: {metric}'}

        try:
            if not self._connect_ssh(vm_conn):
                return False, {'error': 'SSH connection failed'}

            result = benchmark_methods[metric](vm_conn, boot_mgr)
            return True, result

        except Exception as e:
            logger.error(f"Benchmark {metric} failed: {e}")
            return False, {'error': str(e), 'metric': metric}
        finally:
            self._disconnect_ssh()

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
            logger.warning(f"SSH connection failed: {e}")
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

    def _benchmark_boot_time(self, vm_conn: Dict, boot_mgr, cold: bool = True) -> Dict:
        """Benchmark boot time"""
        values = []

        # Warmup
        for _ in range(self.warmup):
            if cold:
                boot_mgr.shutdown()
                time.sleep(5)
            success, details = boot_mgr.boot()
            if success:
                values.append(details.get('boot_time', 0))
            time.sleep(2)

        # Actual iterations
        for i in range(self.iterations):
            if cold:
                boot_mgr.shutdown()
                time.sleep(5)
            success, details = boot_mgr.boot()
            if success:
                boot_time = details.get('boot_time', 0)
                values.append(boot_time)
                logger.info(f"Boot iteration {i+1}: {boot_time:.2f}s")
            else:
                logger.warning(f"Boot iteration {i+1} failed")
            time.sleep(2)

        if not values:
            return {'error': 'No successful boot measurements', 'metric': 'boot_time'}

        return {
            'metric': 'boot_time',
            'value': statistics.mean(values),
            'unit': 'seconds',
            'iterations': len(values),
            'raw_values': values,
            'details': {
                'min': min(values),
                'max': max(values),
                'median': statistics.median(values),
                'stdev': statistics.stdev(values) if len(values) > 1 else 0,
                'cold_boot': cold
            }
        }

    def _benchmark_memory(self, vm_conn: Dict, boot_mgr) -> Dict:
        """Benchmark memory usage"""
        values = []

        for i in range(self.iterations):
            # Get memory info
            exit_code, output, error = self._run_cmd("free -b", timeout=10)
            if exit_code == 0:
                lines = output.strip().split('\n')
                for line in lines:
                    if line.startswith('Mem:'):
                        parts = line.split()
                        total = int(parts[1])
                        used = int(parts[2])
                        available = int(parts[6]) if len(parts) > 6 else int(parts[3])
                        usage_pct = (used / total) * 100
                        values.append(usage_pct)
                        break

            # Also get detailed memory info
            exit_code, output, error = self._run_cmd("cat /proc/meminfo", timeout=10)
            time.sleep(1)

        if not values:
            return {'error': 'No memory measurements', 'metric': 'memory_usage'}

        return {
            'metric': 'memory_usage',
            'value': statistics.mean(values),
            'unit': 'percent',
            'iterations': len(values),
            'raw_values': values,
            'details': {
                'min': min(values),
                'max': max(values),
                'median': statistics.median(values),
                'stdev': statistics.stdev(values) if len(values) > 1 else 0
            }
        }

    def _benchmark_disk(self, vm_conn: Dict, boot_mgr) -> Dict:
        """Benchmark disk usage and I/O"""
        results = {}

        # Disk usage
        exit_code, output, error = self._run_cmd("df -B1 /", timeout=10)
        if exit_code == 0:
            lines = output.strip().split('\n')
            if len(lines) > 1:
                parts = lines[1].split()
                total = int(parts[1])
                used = int(parts[2])
                available = int(parts[3])
                usage_pct = (used / total) * 100
                results['disk_usage_pct'] = usage_pct
                results['disk_total_bytes'] = total
                results['disk_used_bytes'] = used
                results['disk_available_bytes'] = available

        # Disk I/O benchmark (using dd)
        io_results = []
        for i in range(min(3, self.iterations)):  # Limit I/O tests
            # Write test
            exit_code, output, error = self._run_cmd(
                "dd if=/dev/zero of=/tmp/test_io bs=1M count=100 oflag=direct 2>&1", timeout=30
            )
            if exit_code == 0:
                # Parse dd output for speed
                for line in output.split('\n'):
                    if 'copied' in line and 'MB/s' in line:
                        speed_str = line.split(',')[-1].strip().split()[0]
                        try:
                            io_results.append(float(speed_str))
                        except ValueError:
                            pass

            # Read test
            exit_code, output, error = self._run_cmd(
                "dd if=/tmp/test_io of=/dev/null bs=1M iflag=direct 2>&1", timeout=30
            )
            if exit_code == 0:
                for line in output.split('\n'):
                    if 'copied' in line and 'MB/s' in line:
                        speed_str = line.split(',')[-1].strip().split()[0]
                        try:
                            io_results.append(float(speed_str))
                        except ValueError:
                            pass

            # Cleanup
            self._run_cmd("rm -f /tmp/test_io", timeout=5)
            time.sleep(1)

        results['disk_io_speeds'] = io_results

        if 'disk_usage_pct' in results:
            return {
                'metric': 'disk_usage',
                'value': results['disk_usage_pct'],
                'unit': 'percent',
                'iterations': 1,
                'raw_values': [results['disk_usage_pct']],
                'details': results
            }
        else:
            return {'error': 'Could not measure disk usage', 'metric': 'disk_usage'}

    def _benchmark_cpu(self, vm_conn: Dict, boot_mgr) -> Dict:
        """Benchmark CPU performance"""
        values = []

        # Get CPU info
        exit_code, output, error = self._run_cmd("lscpu", timeout=10)
        cpu_info = {}
        if exit_code == 0:
            for line in output.split('\n'):
                if ':' in line:
                    key, val = line.split(':', 1)
                    cpu_info[key.strip()] = val.strip()

        # Run CPU benchmark (simple calculation)
        for i in range(self.iterations):
            # Use sysbench if available, otherwise simple test
            exit_code, output, error = self._run_cmd(
                "which sysbench", timeout=5
            )
            if exit_code == 0:
                exit_code, output, error = self._run_cmd(
                    "sysbench cpu --cpu-max-prime=20000 --threads=2 run 2>&1", timeout=60
                )
                for line in output.split('\n'):
                    if 'events per second:' in line:
                        try:
                            eps = float(line.split(':')[1].strip())
                            values.append(eps)
                        except ValueError:
                            pass
            else:
                # Simple prime calculation test
                start = time.time()
                exit_code, output, error = self._run_cmd(
                    "python3 -c \"import math; [math.isprime(i) for i in range(100000)]\"", timeout=30
                )
                elapsed = time.time() - start
                if exit_code == 0:
                    values.append(100000 / elapsed)  # operations per second

            time.sleep(1)

        if not values:
            return {'error': 'No CPU measurements', 'metric': 'cpu_usage'}

        return {
            'metric': 'cpu_usage',
            'value': statistics.mean(values),
            'unit': 'ops/sec' if 'sysbench' not in str(values) else 'events/sec',
            'iterations': len(values),
            'raw_values': values,
            'details': {
                'min': min(values),
                'max': max(values),
                'median': statistics.median(values),
                'stdev': statistics.stdev(values) if len(values) > 1 else 0,
                'cpu_info': cpu_info
            }
        }

    def _benchmark_network(self, vm_conn: Dict, boot_mgr) -> Dict:
        """Benchmark network throughput"""
        values = []

        # Test with iperf3 if available
        exit_code, output, error = self._run_cmd("which iperf3", timeout=5)
        if exit_code == 0:
            # Need iperf3 server - skip for now
            pass

        # Simple test with curl download
        for i in range(min(3, self.iterations)):
            exit_code, output, error = self._run_cmd(
                "curl -s -o /dev/null -w '%{speed_download}' http://speedtest.tele2.net/10MB.zip --max-time 30",
                timeout=35
            )
            if exit_code == 0:
                try:
                    speed_bps = float(output.strip())
                    speed_mbps = speed_bps / 1_000_000
                    values.append(speed_mbps)
                except ValueError:
                    pass
            time.sleep(2)

        if not values:
            # Try ping latency as fallback
            exit_code, output, error = self._run_cmd("ping -c 10 8.8.8.8", timeout=15)
            latencies = []
            if exit_code == 0:
                for line in output.split('\n'):
                    if 'time=' in line:
                        try:
                            time_part = line.split('time=')[1].split()[0]
                            latencies.append(float(time_part))
                        except (ValueError, IndexError):
                            pass

            if latencies:
                return {
                    'metric': 'network_throughput',
                    'value': statistics.mean(latencies),
                    'unit': 'ms (latency)',
                    'iterations': len(latencies),
                    'raw_values': latencies,
                    'details': {
                        'min': min(latencies),
                        'max': max(latencies),
                        'median': statistics.median(latencies),
                        'type': 'latency'
                    }
                }
            return {'error': 'No network measurements', 'metric': 'network_throughput'}

        return {
            'metric': 'network_throughput',
            'value': statistics.mean(values),
            'unit': 'Mbps',
            'iterations': len(values),
            'raw_values': values,
            'details': {
                'min': min(values),
                'max': max(values),
                'median': statistics.median(values),
                'stdev': statistics.stdev(values) if len(values) > 1 else 0,
                'type': 'throughput'
            }
        }

    def run_all_benchmarks(self, vm_conn: Dict, boot_mgr) -> List[Dict]:
        """Run all configured benchmarks"""
        results = []

        for metric in self.benchmark_config.get('metrics', [
            'boot_time', 'memory_usage', 'disk_usage', 'cpu_usage', 'network_throughput'
        ]):
            success, result = self.run_benchmark(vm_conn, metric, boot_mgr)
            if success:
                results.append(result)
            else:
                results.append({'metric': metric, 'error': result.get('error', 'Unknown error')})

        return results

    def save_benchmark_results(self, results: List[Dict], artifacts_dir: Path):
        """Save benchmark results"""
        bench_dir = artifacts_dir / "benchmarks"
        bench_dir.mkdir(parents=True, exist_ok=True)

        # Save JSON
        json_file = bench_dir / "benchmarks.json"
        with open(json_file, 'w') as f:
            json.dump(results, f, indent=2, default=str)

        # Save CSV for easy analysis
        csv_file = bench_dir / "benchmarks.csv"
        with open(csv_file, 'w') as f:
            f.write("metric,value,unit,iterations,min,max,median,stdev\n")
            for r in results:
                if 'error' not in r:
                    d = r.get('details', {})
                    f.write(f"{r.get('metric')},{r.get('value')},{r.get('unit')},{r.get('iterations')},"
                           f"{d.get('min','')},{d.get('max','')},{d.get('median','')},{d.get('stdev','')}\n")

        logger.info(f"Benchmark results saved to {bench_dir}")