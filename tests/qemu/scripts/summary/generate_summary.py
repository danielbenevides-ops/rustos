#!/usr/bin/env python3"
"""
Summary Report Generator
Generates markdown summary from test artifacts
"""

import argparse
import json
from pathlib import Path
from typing import Dict, List, Any
from datetime import datetime

def load_all_data(artifacts_dir: Path) -> Dict:
    """Load all test data from artifacts"""
    data = {
        'reports': [],
        'benchmarks': [],
        'regressions': None,
        'logs': []
    }

    for item in artifacts_dir.iterdir():
        if item.is_dir():
            # Look for reports
            for report in item.glob("*.json"):
                if 'report' in report.name:
                    try:
                        with open(report, 'r') as f:
                            data['reports'].append(json.load(f))
                    except Exception:
                        pass
                elif 'regression' in report.name:
                    try:
                        with open(report, 'r') as f:
                            data['regressions'] = json.load(f)
                    except Exception:
                        pass

            # Look for benchmarks
            bench_dir = item / "benchmarks"
            if bench_dir.exists():
                for bench in bench_dir.glob("*.json"):
                    try:
                        with open(bench, 'r') as f:
                            data['benchmarks'].append(json.load(f))
                    except Exception:
                        pass

    return data

def generate_markdown(data: Dict) -> str:
    """Generate markdown summary"""
    md = []
    md.append("# QEMU Test Automation Summary")
    md.append(f"\n**Generated:** {datetime.now().strftime('%Y-%m-%d %H:%M:%S UTC')}")
    md.append(f"**Total VMs Tested:** {len(data['reports'])}")
    md.append("")

    # Overall summary
    total_tests = 0
    total_passed = 0
    total_failed = 0
    vm_results = []

    for report in data['reports']:
        summary = report.get('summary', {})
        total_tests += summary.get('total_tests', 0)
        total_passed += summary.get('passed_tests', 0)
        total_failed += summary.get('failed_tests', 0)

        for vm in report.get('vms', []):
            vm_results.append(vm)

    md.append("## Overall Results")
    md.append(f"- **Total Tests:** {total_tests}")
    md.append(f"- **Passed:** {total_passed} ({total_passed/total_tests*100:.1f}%)" if total_tests > 0 else "- **Passed:** 0")
    md.append(f"- **Failed:** {total_failed} ({total_failed/total_tests*100:.1f}%)" if total_tests > 0 else "- **Failed:** 0")
    md.append("")

    # Per-VM results
    md.append("## Per-VM Results")
    md.append("")
    md.append("| VM ID | Arch | Firmware | Duration | Status | Tests | Failed |")
    md.append("|-------|------|----------|----------|--------|-------|--------|")

    for vm in vm_results:
        status = "✅ PASS" if vm['passed'] else "❌ FAIL"
        failed_count = len(vm.get('failed_tests', []))
        md.append(f"| {vm['vm_id']} | {vm['arch']} | {vm['firmware']} | {vm['duration']:.1f}s | {status} | {len(vm['tests'])} | {failed_count} |")

    md.append("")

    # Failed tests details
    failed_tests = []
    for vm in vm_results:
        for test in vm.get('tests', []):
            if not test['passed']:
                failed_tests.append({
                    'vm': vm['vm_id'],
                    'test': test['name'],
                    'error': test.get('error', 'Unknown error'),
                    'duration': test['duration']
                })

    if failed_tests:
        md.append("## Failed Tests")
        md.append("")
        md.append("| VM | Test | Duration | Error |")
        md.append("|----|------|----------|-------|")
        for ft in failed_tests:
            error = ft['error'][:100] + "..." if len(ft['error']) > 100 else ft['error']
            md.append(f"| {ft['vm']} | {ft['test']} | {ft['duration']:.1f}s | {error} |")
        md.append("")

    # Benchmark summary
    if data['benchmarks']:
        md.append("## Benchmark Results")
        md.append("")

        # Aggregate benchmarks
        by_metric = {}
        for bench_data in data['benchmarks']:
            if 'aggregated' in bench_data:
                for metric, values in bench_data['aggregated'].items():
                    if metric not in by_metric:
                        by_metric[metric] = []
                    by_metric[metric].append(values)

        md.append("| Metric | Mean | Median | Min | Max | Unit | Samples |")
        md.append("|--------|------|--------|-----|-----|------|---------|")
        for metric, values_list in by_metric.items():
            all_values = []
            for v in values_list:
                all_values.extend(v.get('raw_values', []))

            if all_values:
                md.append(f"| {metric} | {statistics.mean(all_values):.2f} | {statistics.median(all_values):.2f} | "
                         f"{min(all_values):.2f} | {max(all_values):.2f} | {values_list[0].get('unit', '')} | {len(all_values)} |")

        md.append("")

    # Regression alerts
    if data['regressions'] and data['regressions'].get('alerts'):
        md.append("## ⚠️ Regression Alerts")
        md.append("")
        md.append("| VM | Metric | Baseline | Current | Change | Threshold | Severity |")
        md.append("|----|--------|----------|---------|--------|-----------|----------|")
        for alert in data['regressions']['alerts']:
            md.append(f"| {alert['vm']} | {alert['metric']} | {alert['baseline']:.2f} | "
                     f"{alert['current']:.2f} | {alert['change_pct']:.1f}% | {alert['threshold']}% | {alert['severity']} |")
        md.append("")

    # Artifacts
    md.append("## Artifacts")
    md.append("")
    md.append("- Test reports: `artifacts/report_*.json`")
    md.append("- Benchmarks: `artifacts/*/benchmarks/benchmarks.json`")
    md.append("- Logs: `artifacts/*/logs/`")
    md.append("- Screenshots: `artifacts/*/screenshots/`")
    md.append("- Videos: `artifacts/*/video/`")
    md.append("")

    return "\n".join(md)

def main():
    parser = argparse.ArgumentParser(description='Generate summary report')
    parser.add_argument('--artifacts-dir', required=True, help='Artifacts directory')
    parser.add_argument('--output', required=True, help='Output markdown file')

    args = parser.parse_args()

    artifacts_dir = Path(args.artifacts_dir)
    output_path = Path(args.output)

    data = load_all_data(artifacts_dir)
    markdown = generate_markdown(data)

    output_path.parent.mkdir(parents=True, exist_ok=True)
    with open(output_path, 'w') as f:
        f.write(markdown)

    print(f"Summary generated: {output_path}")

if __name__ == '__main__':
    import statistics
    main()