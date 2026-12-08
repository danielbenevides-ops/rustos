#!/usr/bin/env python3
"""
Benchmark Aggregation Script
Aggregates benchmark results across multiple test runs
"""

import argparse
import json
import statistics
from pathlib import Path
from typing import Dict, List, Any
from datetime import datetime

def load_benchmark_data(artifacts_dir: Path) -> List[Dict]:
    """Load benchmark data from all VM artifacts"""
    all_benchmarks = []

    for vm_dir in artifacts_dir.iterdir():
        if not vm_dir.is_dir():
            continue

        bench_file = vm_dir / "benchmarks" / "benchmarks.json"
        if bench_file.exists():
            try:
                with open(bench_file, 'r') as f:
                    data = json.load(f)
                    for bench in data:
                        bench['vm_dir'] = vm_dir.name
                        all_benchmarks.append(bench)
            except Exception as e:
                print(f"Warning: Failed to load {bench_file}: {e}")

    return all_benchmarks

def aggregate_benchmarks(benchmarks: List[Dict]) -> Dict:
    """Aggregate benchmarks by metric"""
    by_metric: Dict[str, List[Dict]] = {}

    for bench in benchmarks:
        if 'error' in bench:
            continue
        metric = bench.get('metric')
        if metric:
            if metric not in by_metric:
                by_metric[metric] = []
            by_metric[metric].append(bench)

    aggregated = {}
    for metric, results in by_metric.items():
        values = [r.get('value', 0) for r in results if 'value' in r]
        if not values:
            continue

        aggregated[metric] = {
            'count': len(values),
            'mean': statistics.mean(values),
            'median': statistics.median(values),
            'min': min(values),
            'max': max(values),
            'stdev': statistics.stdev(values) if len(values) > 1 else 0,
            'unit': results[0].get('unit', ''),
            'raw_values': values,
            'by_vm': {}
        }

        # Group by VM
        for r in results:
            vm = r.get('vm_dir', 'unknown')
            if vm not in aggregated[metric]['by_vm']:
                aggregated[metric]['by_vm'][vm] = []
            aggregated[metric]['by_vm'][vm].append(r.get('value', 0))

    return aggregated

def compare_with_baseline(aggregated: Dict, baseline_path: Path) -> Dict:
    """Compare aggregated results with baseline"""
    if not baseline_path.exists():
        return {'status': 'no_baseline'}

    with open(baseline_path, 'r') as f:
        baseline = json.load(f)

    comparison = {}
    for metric, data in aggregated.items():
        baseline_key = metric  # baseline uses metric as key
        if baseline_key in baseline.get('benchmarks', {}):
            baseline_value = baseline['benchmarks'][baseline_key]
            current_value = data['mean']

            if baseline_value > 0:
                pct_change = ((current_value - baseline_value) / baseline_value) * 100
                comparison[metric] = {
                    'baseline': baseline_value,
                    'current': current_value,
                    'change_pct': pct_change,
                    'improved': pct_change < 0
                }

    return comparison

def main():
    parser = argparse.ArgumentParser(description='Aggregate benchmark results')
    parser.add_argument('--artifacts-dir', required=True, help='Artifacts directory')
    parser.add_argument('--output', required=True, help='Output JSON file')
    parser.add_argument('--baseline', help='Baseline JSON file')

    args = parser.parse_args()

    artifacts_dir = Path(args.artifacts_dir)
    output_path = Path(args.output)
    baseline_path = Path(args.baseline) if args.baseline else None

    benchmarks = load_benchmark_data(artifacts_dir)
    print(f"Loaded {len(benchmarks)} benchmark results from {len(list(artifacts_dir.iterdir()))} VMs")

    aggregated = aggregate_benchmarks(benchmarks)

    result = {
        'timestamp': datetime.now().isoformat(),
        'total_vms': len(set(b.get('vm_dir') for b in benchmarks)),
        'total_benchmarks': len(benchmarks),
        'aggregated': aggregated
    }

    if baseline_path:
        result['baseline_comparison'] = compare_with_baseline(aggregated, baseline_path)

    output_path.parent.mkdir(parents=True, exist_ok=True)
    with open(output_path, 'w') as f:
        json.dump(result, f, indent=2, default=str)

    print(f"Aggregation complete. Results saved to {output_path}")
    for metric, data in aggregated.items():
        print(f"  {metric}: {data['mean']:.2f} {data['unit']} (n={data['count']})")

if __name__ == '__main__':
    main()