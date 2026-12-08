#!/usr/bin/env python3
"""
Regression Analyzer for QEMU Test Results
Compares current results against baseline
"""

import argparse
import json
import os
import sys
from pathlib import Path
from typing import Dict, List, Any
from datetime import datetime

def load_reports(reports_dir: Path) -> List[Dict]:
    """Load all test reports from directory"""
    reports = []
    for report_file in reports_dir.glob("*.json"):
        try:
            with open(report_file, 'r') as f:
                report = json.load(f)
                reports.append(report)
        except Exception as e:
            print(f"Warning: Failed to load {report_file}: {e}")
    return reports

def load_baseline(baseline_path: Path) -> Dict:
    """Load baseline data"""
    if baseline_path.exists():
        with open(baseline_path, 'r') as f:
            return json.load(f)
    return {}

def analyze_regression(reports: List[Dict], baseline: Dict, thresholds: Dict) -> Dict:
    """Analyze reports for regressions"""
    alerts = []

    for report in reports:
        for vm in report.get('vms', []):
            vm_key = f"{vm['arch']}_{vm['firmware']}"

            for test in vm.get('tests', []):
                if test['name'].startswith('benchmark_'):
                    metric = test['name'].replace('benchmark_', '')
                    baseline_key = f"{vm_key}_{metric}"

                    if baseline_key in baseline.get('benchmarks', {}):
                        baseline_value = baseline['benchmarks'][baseline_key]
                        current_value = test['details'].get('value', 0)

                        if baseline_value > 0:
                            pct_change = ((current_value - baseline_value) / baseline_value) * 100
                            threshold_key = f"{metric}_pct"
                            threshold = thresholds.get(threshold_key, 10)

                            if pct_change > threshold:
                                alerts.append({
                                    'vm': vm['vm_id'],
                                    'arch': vm['arch'],
                                    'firmware': vm['firmware'],
                                    'metric': metric,
                                    'baseline': baseline_value,
                                    'current': current_value,
                                    'change_pct': pct_change,
                                    'threshold': threshold,
                                    'severity': 'high' if pct_change > threshold * 2 else 'medium'
                                })

    return {
        'timestamp': datetime.now().isoformat(),
        'total_vms': len(reports),
        'alerts': alerts,
        'alert_count': len(alerts),
        'thresholds': thresholds
    }

def main():
    parser = argparse.ArgumentParser(description='Analyze test results for regressions')
    parser.add_argument('--reports-dir', required=True, help='Directory containing test reports')
    parser.add_argument('--baseline', required=True, help='Baseline JSON file')
    parser.add_argument('--output', required=True, help='Output regression report')
    parser.add_argument('--threshold-boot-time', type=float, default=15, help='Boot time threshold %')
    parser.add_argument('--threshold-memory', type=float, default=10, help='Memory threshold %')
    parser.add_argument('--threshold-disk', type=float, default=5, help='Disk threshold %')

    args = parser.parse_args()

    thresholds = {
        'boot_time_pct': args.threshold_boot_time,
        'memory_pct': args.threshold_memory,
        'disk_pct': args.threshold_disk,
    }

    reports_dir = Path(args.reports_dir)
    baseline_path = Path(args.baseline)
    output_path = Path(args.output)

    reports = load_reports(reports_dir)
    baseline = load_baseline(baseline_path)

    if not reports:
        print("No reports found")
        sys.exit(1)

    result = analyze_regression(reports, baseline, thresholds)

    output_path.parent.mkdir(parents=True, exist_ok=True)
    with open(output_path, 'w') as f:
        json.dump(result, f, indent=2)

    print(f"Regression analysis complete: {result['alert_count']} alerts")
    for alert in result['alerts']:
        print(f"  {alert['vm']} - {alert['metric']}: {alert['change_pct']:.1f}% (threshold: {alert['threshold']}%)")

    if result['alert_count'] > 0:
        sys.exit(1)

if __name__ == '__main__':
    main()