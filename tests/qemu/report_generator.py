#!/usr/bin/env python3
# report_generator.py - Generate HTML/JSON test reports
# Usage: python3 report_generator.py --input-dir <dir> --output <file> --format html|json

import argparse
import json
import sys
import os
import glob
from pathlib import Path
from datetime import datetime
from typing import Dict, List, Any, Optional
from dataclasses import dataclass, asdict
import re


@dataclass
class TestResult:
    test_name: str
    status: str
    duration: float
    output: str
    error: str
    artifacts: List[str]
    vnc_port: int
    ssh_port: int
    timestamp: str = ""


@dataclass
class TestSuite:
    name: str
    iso_path: str
    start_time: str
    end_time: str
    total_tests: int
    passed: int
    failed: int
    errors: int
    timeouts: int
    skipped: int
    results: List[TestResult]


class ReportGenerator:
    def __init__(self, input_dir: Path, title: str = "QEMU Test Report"):
        self.input_dir = Path(input_dir)
        self.title = title
        self.suites: List[TestSuite] = []
    
    def parse_json_results(self, json_path: Path) -> Optional[TestSuite]:
        """Parse results from parallel_runner.py JSON output."""
        try:
            with open(json_path) as f:
                data = json.load(f)
            
            results = []
            for r in data.get("results", []):
                results.append(TestResult(
                    test_name=r.get("test_name", ""),
                    status=r.get("status", "UNKNOWN"),
                    duration=r.get("duration", 0),
                    output=r.get("output", ""),
                    error=r.get("error", ""),
                    artifacts=r.get("artifacts", []),
                    vnc_port=r.get("vnc_port", 0),
                    ssh_port=r.get("ssh_port", 0),
                    timestamp=data.get("timestamp", ""),
                ))
            
            passed = sum(1 for r in results if r.status == "PASSED")
            failed = sum(1 for r in results if r.status == "FAILED")
            errors = sum(1 for r in results if r.status == "ERROR")
            timeouts = sum(1 for r in results if r.status == "TIMEOUT")
            skipped = sum(1 for r in results if r.status == "SKIPPED")
            
            return TestSuite(
                name="parallel_runner",
                iso_path=data.get("iso_path", ""),
                start_time=data.get("timestamp", ""),
                end_time=datetime.now().isoformat(),
                total_tests=len(results),
                passed=passed,
                failed=failed,
                errors=errors,
                timeouts=timeouts,
                skipped=skipped,
                results=results,
            )
        except Exception as e:
            print(f"Error parsing {json_path}: {e}", file=sys.stderr)
            return None
    
    def parse_junit_xml(self, xml_path: Path) -> Optional[TestSuite]:
        """Parse results from JUnit XML."""
        try:
            import xml.etree.ElementTree as ET
            tree = ET.parse(xml_path)
            root = tree.getroot()
            
            # Handle both testsuites and testsuite root
            if root.tag == "testsuites":
                testsuite = root.find("testsuite")
            else:
                testsuite = root
            
            if testsuite is None:
                return None
            
            results = []
            for testcase in testsuite.findall("testcase"):
                name = testcase.get("name", "")
                classname = testcase.get("classname", "")
                time_str = testcase.get("time", "0")
                duration = float(time_str) if time_str else 0
                
                failure = testcase.find("failure")
                if failure is not None:
                    status = failure.get("type", "FAILED")
                    error_msg = failure.get("message", "")
                    output = failure.text or ""
                else:
                    status = "PASSED"
                    error_msg = ""
                    output = ""
                
                system_out = testcase.find("system-out")
                if system_out is not None and system_out.text:
                    output = system_out.text + "\n" + output
                
                # Extract artifacts from properties
                artifacts = []
                for prop in testcase.findall("property"):
                    if prop.get("name") == "artifact":
                        artifacts.append(prop.get("value", ""))
                
                results.append(TestResult(
                    test_name=name,
                    status=status,
                    duration=duration,
                    output=output,
                    error=error_msg,
                    artifacts=artifacts,
                    vnc_port=0,
                    ssh_port=0,
                ))
            
            passed = sum(1 for r in results if r.status == "PASSED")
            failed = sum(1 for r in results if r.status == "FAILED")
            errors = sum(1 for r in results if r.status == "ERROR")
            timeouts = sum(1 for r in results if r.status == "TIMEOUT")
            skipped = sum(1 for r in results if r.status == "SKIPPED")
            
            return TestSuite(
                name="junit",
                iso_path="",
                start_time=testsuite.get("timestamp", ""),
                end_time=datetime.now().isoformat(),
                total_tests=len(results),
                passed=passed,
                failed=failed,
                errors=errors,
                timeouts=timeouts,
                skipped=skipped,
                results=results,
            )
        except Exception as e:
            print(f"Error parsing {xml_path}: {e}", file=sys.stderr)
            return None
    
    def parse_log_directory(self, log_dir: Path) -> List[TestResult]:
        """Parse individual test logs from artifact directories."""
        results = []
        
        # Look for test result patterns in log files
        log_files = list(log_dir.rglob("*.log"))
        
        for log_file in log_files:
            try:
                content = log_file.read_text(errors="ignore")
                
                # Try to extract test name from path
                test_name = log_file.stem.replace("_", "-")
                
                # Determine status from content
                status = "UNKNOWN"
                if "PASSED" in content.upper() or "SUCCESS" in content.upper():
                    status = "PASSED"
                elif "FAILED" in content.upper() or "ERROR" in content.upper():
                    status = "FAILED"
                
                results.append(TestResult(
                    test_name=test_name,
                    status=status,
                    duration=0,
                    output=content[-5000:],  # Last 5000 chars
                    error="",
                    artifacts=[str(log_file)],
                    vnc_port=0,
                    ssh_port=0,
                ))
            except Exception:
                pass
        
        return results
    
    def discover_results(self) -> List[TestSuite]:
        """Discover and parse all result files in input directory."""
        suites = []
        
        # 1. Look for parallel_runner JSON results
        for json_file in self.input_dir.rglob("*results*.json"):
            suite = self.parse_json_results(json_file)
            if suite:
                suites.append(suite)
        
        # 2. Look for JUnit XML results
        for xml_file in self.input_dir.rglob("*results*.xml"):
            suite = self.parse_junit_xml(xml_file)
            if suite:
                suites.append(suite)
        
        # 3. Look for artifact directories with logs
        for artifact_dir in self.input_dir.iterdir():
            if artifact_dir.is_dir() and "artifact" in artifact_dir.name.lower():
                results = self.parse_log_directory(artifact_dir)
                if results:
                    passed = sum(1 for r in results if r.status == "PASSED")
                    failed = sum(1 for r in results if r.status == "FAILED")
                    errors = sum(1 for r in results if r.status == "ERROR")
                    
                    suites.append(TestSuite(
                        name=artifact_dir.name,
                        iso_path="",
                        start_time="",
                        end_time=datetime.now().isoformat(),
                        total_tests=len(results),
                        passed=passed,
                        failed=failed,
                        errors=errors,
                        timeouts=0,
                        skipped=0,
                        results=results,
                    ))
        
        # 4. If no structured results, create from raw logs
        if not suites:
            results = self.parse_log_directory(self.input_dir)
            if results:
                passed = sum(1 for r in results if r.status == "PASSED")
                failed = sum(1 for r in results if r.status == "FAILED")
                errors = sum(1 for r in results if r.status == "ERROR")
                
                suites.append(TestSuite(
                    name="discovered_logs",
                    iso_path="",
                    start_time="",
                    end_time=datetime.now().isoformat(),
                    total_tests=len(results),
                    passed=passed,
                    failed=failed,
                    errors=errors,
                    timeouts=0,
                    skipped=0,
                    results=results,
                ))
        
        self.suites = suites
        return suites
    
    def generate_html(self, output_path: Path) -> None:
        """Generate HTML report."""
        self.discover_results()
        
        # Calculate totals
        total_tests = sum(s.total_tests for s in self.suites)
        total_passed = sum(s.passed for s in self.suites)
        total_failed = sum(s.failed for s in self.suites)
        total_errors = sum(s.errors for s in self.suites)
        total_timeouts = sum(s.timeouts for s in self.suites)
        
        html = f"""<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{self.title}</title>
    <style>
        * {{ box-sizing: border-box; }}
        body {{ font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; margin: 0; padding: 20px; background: #f5f5f5; }}
        .container {{ max-width: 1200px; margin: 0 auto; background: white; border-radius: 8px; box-shadow: 0 2px 10px rgba(0,0,0,0.1); overflow: hidden; }}
        header {{ background: linear-gradient(135deg, #667eea 0%, #764ba2 100%); color: white; padding: 30px; }}
        h1 {{ margin: 0; font-size: 2em; }}
        .meta {{ opacity: 0.9; margin-top: 10px; }}
        .summary {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 15px; padding: 20px; background: #f8f9fa; border-bottom: 1px solid #eee; }}
        .stat {{ text-align: center; padding: 15px; background: white; border-radius: 6px; box-shadow: 0 1px 3px rgba(0,0,0,0.05); }}
        .stat-value {{ font-size: 2.5em; font-weight: bold; line-height: 1; }}
        .stat-label {{ color: #666; font-size: 0.9em; margin-top: 5px; }}
        .passed {{ color: #28a745; }}
        .failed {{ color: #dc3545; }}
        .error {{ color: #fd7e14; }}
        .timeout {{ color: #ffc107; }}
        .skipped {{ color: #6c757d; }}
        .suite {{ border-bottom: 1px solid #eee; }}
        .suite:last-child {{ border-bottom: none; }}
        .suite-header {{ padding: 20px; background: #f8f9fa; cursor: pointer; display: flex; justify-content: space-between; align-items: center; }}
        .suite-header:hover {{ background: #e9ecef; }}
        .suite-title {{ font-weight: 600; font-size: 1.1em; }}
        .suite-stats {{ display: flex; gap: 15px; font-size: 0.9em; }}
        .suite-content {{ padding: 20px; display: none; }}
        .suite.open .suite-content {{ display: block; }}
        .test-table {{ width: 100%; border-collapse: collapse; }}
        .test-table th {{ text-align: left; padding: 12px; background: #f8f9fa; border-bottom: 2px solid #dee2e6; font-weight: 600; }}
        .test-table td {{ padding: 12px; border-bottom: 1px solid #eee; }}
        .test-table tr:hover {{ background: #f8f9fa; }}
        .status-badge {{ display: inline-block; padding: 4px 10px; border-radius: 12px; font-size: 0.8em; font-weight: 600; }}
        .status-passed {{ background: #d4edda; color: #155724; }}
        .status-failed {{ background: #f8d7da; color: #721c24; }}
        .status-error {{ background: #fff3cd; color: #856404; }}
        .status-timeout {{ background: #ffeeba; color: #856404; }}
        .status-skipped {{ background: #e2e3e5; color: #383d41; }}
        .status-unknown {{ background: #d1ecf1; color: #0c5460; }}
        .details {{ font-family: monospace; font-size: 0.85em; background: #f8f9fa; padding: 15px; border-radius: 4px; overflow-x: auto; max-height: 300px; overflow-y: auto; }}
        .artifact-link {{ color: #667eea; text-decoration: none; }}
        .artifact-link:hover {{ text-decoration: underline; }}
        .expand-all {{ background: none; border: none; color: #667eea; cursor: pointer; font-size: 0.9em; padding: 5px 10px; }}
        .expand-all:hover {{ text-decoration: underline; }}
        .no-results {{ text-align: center; padding: 60px; color: #666; }}
        @media (max-width: 768px) {{
            .summary {{ grid-template-columns: repeat(2, 1fr); }}
            .test-table {{ font-size: 0.9em; }}
        }}
    </style>
</head>
<body>
    <div class="container">
        <header>
            <h1>{self.title}</h1>
            <div class="meta">
                Generated: {datetime.now().strftime('%Y-%m-%d %H:%M:%S')}<br>
                Test Suites: {len(self.suites)} | Total Tests: {total_tests}
            </div>
        </header>
        
        <div class="summary">
            <div class="stat">
                <div class="stat-value passed">{total_passed}</div>
                <div class="stat-label">Passed</div>
            </div>
            <div class="stat">
                <div class="stat-value failed">{total_failed}</div>
                <div class="stat-label">Failed</div>
            </div>
            <div class="stat">
                <div class="stat-value error">{total_errors}</div>
                <div class="stat-label">Errors</div>
            </div>
            <div class="stat">
                <div class="stat-value timeout">{total_timeouts}</div>
                <div class="stat-label">Timeouts</div>
            </div>
            <div class="stat">
                <div class="stat-value">{total_tests}</div>
                <div class="stat-label">Total</div>
            </div>
        </div>
        
        <div style="padding: 20px;">
            <button class="expand-all" onclick="toggleAll(true)">Expand All</button>
            <button class="expand-all" onclick="toggleAll(false)" style="margin-left: 10px;">Collapse All</button>
        </div>
"""
        
        if not self.suites:
            html += """
        <div class="no-results">
            <h2>No test results found</h2>
            <p>No test result files were discovered in the input directory.</p>
        </div>
"""
        else:
            for i, suite in enumerate(self.suites):
                html += f"""
        <div class="suite" id="suite-{i}">
            <div class="suite-header" onclick="toggleSuite({i})">
                <span class="suite-title">{suite.name}</span>
                <span class="suite-stats">
                    <span class="passed">✓ {suite.passed}</span>
                    <span class="failed">✗ {suite.failed}</span>
                    <span class="error">⚠ {suite.errors}</span>
                    <span class="timeout">⏱ {suite.timeouts}</span>
                    <span>Total: {suite.total_tests}</span>
                </span>
            </div>
            <div class="suite-content">
                <table class="test-table">
                    <thead>
                        <tr>
                            <th>Test Name</th>
                            <th>Status</th>
                            <th>Duration</th>
                            <th>VNC/SSH</th>
                            <th>Artifacts</th>
                            <th>Details</th>
                        </tr>
                    </thead>
                    <tbody>
"""
                for result in suite.results:
                    status_class = f"status-{result.status.lower()}"
                    artifacts_html = ""
                    if result.artifacts:
                        artifacts_html = "<br>".join(
                            f'<a href="{a}" class="artifact-link" target="_blank">{Path(a).name}</a>'
                            for a in result.artifacts[:5]
                        )
                        if len(result.artifacts) > 5:
                            artifacts_html += f"<br><em>...and {len(result.artifacts) - 5} more</em>"
                    
                    # Truncate output for display
                    display_output = result.output[:2000]
                    if len(result.output) > 2000:
                        display_output += "... (truncated)"
                    
                    html += f"""
                        <tr>
                            <td><strong>{result.test_name}</strong></td>
                            <td><span class="status-badge {status_class}">{result.status}</span></td>
                            <td>{result.duration:.1f}s</td>
                            <td>VNC:{result.vnc_port} / SSH:{result.ssh_port}</td>
                            <td>{artifacts_html or "-"}</td>
                            <td><div class="details">{display_output.replace('<', '&lt;').replace('>', '&gt;')}</div></td>
                        </tr>
"""
                
                html += """
                    </tbody>
                </table>
            </div>
        </div>
"""
        
        html += """
    </div>
    <script>
        function toggleSuite(index) {
            const suite = document.getElementById('suite-' + index);
            suite.classList.toggle('open');
        }
        function toggleAll(expand) {
            document.querySelectorAll('.suite').forEach(s => {
                if (expand) s.classList.add('open');
                else s.classList.remove('open');
            });
        }
        // Auto-expand if there are failures
        document.querySelectorAll('.suite').forEach(s => {
            if (s.querySelector('.status-failed, .status-error, .status-timeout')) {
                s.classList.add('open');
            }
        });
    </script>
</body>
</html>
"""
        
        output_path.write_text(html)
        print(f"HTML report generated: {output_path}")
    
    def generate_json(self, output_path: Path) -> None:
        """Generate JSON report."""
        self.discover_results()
        
        data = {
            "title": self.title,
            "generated": datetime.now().isoformat(),
            "summary": {
                "total_suites": len(self.suites),
                "total_tests": sum(s.total_tests for s in self.suites),
                "passed": sum(s.passed for s in self.suites),
                "failed": sum(s.failed for s in self.suites),
                "errors": sum(s.errors for s in self.suites),
                "timeouts": sum(s.timeouts for s in self.suites),
                "skipped": sum(s.skipped for s in self.suites),
            },
            "suites": []
        }
        
        for suite in self.suites:
            suite_data = asdict(suite)
            # Convert TestResult objects to dicts
            suite_data["results"] = [asdict(r) for r in suite.results]
            data["suites"].append(suite_data)
        
        with open(output_path, "w") as f:
            json.dump(data, f, indent=2)
        
        print(f"JSON report generated: {output_path}")
    
    def generate_markdown(self, output_path: Path) -> None:
        """Generate Markdown report."""
        self.discover_results()
        
        total_tests = sum(s.total_tests for s in self.suites)
        total_passed = sum(s.passed for s in self.suites)
        total_failed = sum(s.failed for s in self.suites)
        total_errors = sum(s.errors for s in self.suites)
        total_timeouts = sum(s.timeouts for s in self.suites)
        
        md = f"""# {self.title}

**Generated:** {datetime.now().strftime('%Y-%m-%d %H:%M:%S')}  
**Test Suites:** {len(self.suites)}  
**Total Tests:** {total_tests}

## Summary

| Status | Count |
|--------|-------|
| ✅ Passed | {total_passed} |
| ❌ Failed | {total_failed} |
| ⚠️ Errors | {total_errors} |
| ⏱️ Timeouts | {total_timeouts} |
| **Total** | **{total_tests}** |

"""
        
        for suite in self.suites:
            md += f"""## {suite.name}

**Tests:** {suite.total_tests} | **Passed:** {suite.passed} | **Failed:** {suite.failed} | **Errors:** {suite.errors} | **Timeouts:** {suite.timeouts}

| Test | Status | Duration | Details |
|------|--------|----------|---------|
"""
            for result in suite.results:
                status_emoji = {
                    "PASSED": "✅",
                    "FAILED": "❌",
                    "ERROR": "⚠️",
                    "TIMEOUT": "⏱️",
                    "SKIPPED": "⏭️",
                }.get(result.status, "❓")
                
                # Truncate output
                output_preview = result.output[:200].replace("\n", " ").replace("|", "\\|")
                if len(result.output) > 200:
                    output_preview += "..."
                
                md += f"| {result.test_name} | {status_emoji} {result.status} | {result.duration:.1f}s | {output_preview} |\n"
            
            md += "\n"
        
        output_path.write_text(md)
        print(f"Markdown report generated: {output_path}")


def main():
    parser = argparse.ArgumentParser(
        description="Generate test reports from QEMU test artifacts",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  python3 report_generator.py --input-dir ./test-results --output report.html --format html
  python3 report_generator.py --input-dir ./artifacts --output summary.json --format json
  python3 report_generator.py --input-dir ./logs --output report.md --format markdown
        """
    )
    
    parser.add_argument("--input-dir", required=True, help="Directory containing test artifacts/results")
    parser.add_argument("--output", required=True, help="Output file path")
    parser.add_argument("--format", choices=["html", "json", "markdown"], default="html", help="Output format")
    parser.add_argument("--title", default="QEMU Test Report", help="Report title")
    
    args = parser.parse_args()
    
    input_dir = Path(args.input_dir)
    if not input_dir.exists():
        print(f"Error: Input directory not found: {input_dir}", file=sys.stderr)
        sys.exit(1)
    
    output_path = Path(args.output)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    
    generator = ReportGenerator(input_dir, args.title)
    
    if args.format == "html":
        generator.generate_html(output_path)
    elif args.format == "json":
        generator.generate_json(output_path)
    elif args.format == "markdown":
        generator.generate_markdown(output_path)
    
    print("Report generation complete!")


if __name__ == "__main__":
    main()